# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Tira da fila de mensagens do framework as chamadas de rastreamento, que não fazem nada
(patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md).

O Android 16 rastreia cada mensagem com o `PerfettoTrace`, atrás de uma opção que no `android-all`
é a constante `false`. Desligado, cada chamada ainda percorre um construtor vazio, e são cerca de um
terço das chamadas de Java de uma mensagem. Aqui cada comando
`PerfettoTrace.…(MQ_CATEGORY, …)….emit()` vira `nop`, e o resto do método fica como está.

A montagem para se algo não for o esperado: a opção ligada; um comando a mais, a menos ou noutro
método; ou, dentro de um comando, uma instrução ou uma chamada que pudesse ter efeito além do
rastreamento.
"""

from __future__ import annotations

import struct

import arquivo_de_classe as ac

OPCOES = "com/android/internal/hidden_from_bootclasspath/android/os/FeatureFlagsImpl"
OPCAO = "perfettoSdkTracingV2"
DEVOLVE_FALSO = bytes((0x03, 0xAC))  # iconst_0, ireturn
RASTREIO = "android/os/PerfettoTrace"
CONSTRUTOR = "android/os/PerfettoTrackEventExtra$Builder"
# Quantos comandos de rastreamento cada método tem.
COMANDOS = {
    "android/os/MessageQueue": {"incAndTraceMessageCount": 1, "traceMessageCount": 1},
    "android/os/Looper": {"loopOnce": 2},
}
# O que um comando chama fora do rastreamento, só para ler um valor.
LEITURAS = {
    ("java/util/concurrent/atomic/AtomicLong", "get"),
    ("android/os/SystemClock", "uptimeMillis"),
}
GETSTATIC, GETFIELD, INVOKEVIRTUAL, INVOKESTATIC = 0xB2, 0xB4, 0xB6, 0xB8
# Tamanho, em bytes, das instruções que só leem: constantes, variáveis locais, campos, i2l e lsub.
TAMANHOS = {
    **dict.fromkeys(range(0x02, 0x0B), 1),  # iconst_*, lconst_*
    **{0x10: 2, 0x11: 3, 0x12: 2, 0x13: 3, 0x14: 3},  # bipush, sipush, ldc, ldc_w, ldc2_w
    **{0x15: 2, 0x16: 2, 0x19: 2},  # iload, lload, aload
    **dict.fromkeys((*range(0x1A, 0x22), *range(0x2A, 0x2E)), 1),  # as mesmas, de 0 a 3
    **{0x65: 1, 0x85: 1},  # lsub, i2l
    **{GETSTATIC: 3, GETFIELD: 3, INVOKEVIRTUAL: 3, INVOKESTATIC: 3},
}


class ErroDeRastreamento(Exception):
    pass


def conferir_opcao(dados: bytes) -> None:
    """Falha se a opção do rastreamento não for a constante `false` em FeatureFlagsImpl."""
    codigos = [m.codigo for m in ac.ler(dados).membros if m.nome == OPCAO and not m.campo]
    if codigos != [DEVOLVE_FALSO]:
        raise ErroDeRastreamento(
            f"{OPCOES}.{OPCAO} não é mais a constante false: o rastreamento da fila de mensagens "
            "passou a ter efeito, e não pode ser retirado"
        )


def _fim_do_comando(classe: ac.Classe, metodo: str, codigo: bytes, inicio: int) -> int:
    posicao = inicio
    while posicao < len(codigo):
        instrucao = codigo[posicao]
        if instrucao not in TAMANHOS:
            raise ErroDeRastreamento(
                f"{classe.nome}.{metodo}: instrução {instrucao:#04x} num comando de rastreamento"
            )
        if instrucao in (INVOKEVIRTUAL, INVOKESTATIC):
            alvo = classe.constantes[struct.unpack_from(">H", codigo, posicao + 1)[0]]
            assert isinstance(alvo, ac.ReferenciaAMembro)
            if (alvo.dono, alvo.nome) == (CONSTRUTOR, "emit"):
                return posicao + TAMANHOS[instrucao]
            if alvo.dono not in (RASTREIO, CONSTRUTOR) and (alvo.dono, alvo.nome) not in LEITURAS:
                raise ErroDeRastreamento(
                    f"{classe.nome}.{metodo}: chamada de {alvo.dono}.{alvo.nome} num comando de "
                    "rastreamento"
                )
        posicao += TAMANHOS[instrucao]
    raise ErroDeRastreamento(f"{classe.nome}.{metodo}: comando de rastreamento sem emit")


def retirar(dados: bytes) -> bytes:
    """O arquivo de uma das classes de COMANDOS com `nop` no lugar de cada comando."""
    classe = ac.ler(dados)
    comecos = {
        bytes((GETSTATIC, *struct.pack(">H", indice)))
        for indice, constante in classe.constantes.items()
        if isinstance(constante, ac.ReferenciaAMembro)
        and (constante.dono, constante.nome) == (RASTREIO, "MQ_CATEGORY")
    }
    achados: dict[str, int] = {}
    for membro in classe.membros:
        codigo = novo = membro.codigo or b""
        for comeco in comecos:
            while (inicio := novo.find(comeco)) >= 0:
                fim = _fim_do_comando(classe, membro.nome, novo, inicio)
                novo = novo[:inicio] + bytes(fim - inicio) + novo[fim:]
                achados[membro.nome] = achados.get(membro.nome, 0) + 1
        if novo != codigo:
            if dados.count(codigo) != 1:
                raise ErroDeRastreamento(f"{classe.nome}.{membro.nome}: código repetido na classe")
            dados = dados.replace(codigo, novo)
    esperados = COMANDOS[classe.nome]
    if achados != esperados:
        raise ErroDeRastreamento(
            f"{classe.nome}: comandos de rastreamento em {achados}, e não em {esperados}"
        )
    return dados
