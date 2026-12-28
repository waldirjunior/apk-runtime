---
status: accepted
---

# O nterp roda no macOS com a base da janela de referências no registrador `x20`

O Runtime passa a interpretar com o nterp, o interpretador em montagem do ART, no lugar do interpretador em C++. No macOS, o registrador `x20` guarda a base da janela em que os objetos ficam, e todo código que lê um objeto ou marca o cartão dele completa o endereço antes. O interpretador em C++ continua no pacote e volta com uma opção da VM. Aceito pelo dono do projeto em 2026-12-28; proposto em 2026-12-24, no [Degrau J](../roadmap/degrau-j-java-mais-rapido.md), depois de o dono do projeto decidir no portão P4 fazer o nterp e o JIT.

## O problema

- No macOS, os objetos ficam numa janela de 4 GiB num endereço alto, e a referência de 32 bits é só a metade baixa do endereço ([ADR 0009](0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)). O código arm64 do ART carrega os 32 bits e os usa direto como endereço.
- O ART não separa "referência" de "endereço" na montagem: o mesmo registrador serve às duas coisas, e nada avisa quem esquece a conversão.
- Dois enganos têm consequências diferentes. Ler um objeto pela metade do endereço derruba o processo na hora, porque o macOS não mapeia nada abaixo de 4 GiB. **Marcar o cartão errado não falha na hora:** o coletor não vê a escrita, libera um objeto em uso, e o estrago aparece longe da causa.

## Como funciona

- **A regra.** A metade baixa de um registrador é sempre a referência. A metade alta pode ser zero ou a da janela, e quem lê o objeto ou calcula o cartão a completa antes. Comparar, guardar e passar adiante só usam a metade baixa.
- **`x20`** é o registrador que o ART reserva para a barreira de leitura dos coletores que movem objetos. O nosso, o de marcação e varredura, não a usa. A base é múltipla de 4 GiB, e por isso `w20`, a metade que o ART testa para saber se há marcação, continua zero. `REFRESH_MARKING_REGISTER`, que o ART já chama em toda entrada no código gerenciado e em toda volta do C++, o carrega.
- **As macros.** `DECODE_HEAP_REF` completa uma referência recém-lida, e nulo continua nulo. `NORMALIZE_HEAP_REF` limpa a metade alta e completa. Com um registrador fora da lista, as duas dão erro de montagem. `UNPOISON_HEAP_REF`, que o AOSP já põe em toda leitura de referência de um campo, passa a completar.
- **A volta ao C++.** Um método que devolve objeto deixa 32 bits em `x0`, e o C++ lê o resultado como ponteiro. Os três pontos por onde o C++ chama código gerenciado completam o resultado.
- **O formato do macOS.** O `gen_mterp.py` do AOSP gera o nterp para ELF. O build converte o resultado (`compilacao/ferramentas/nterp_macho.py`), e nada gerado fica versionado. O nterp inteiro vira um símbolo só, porque os saltos curtos entre as instruções não têm relocação entre blocos no Mach-O.
- **A pilha cheia** é percebida por sinal, como no Android: o nterp lê um endereço abaixo da pilha, que cai numa página protegida quando ela acaba. O interpretador em C++ compara o endereço e nunca dependeu disso. No macOS, a página protegida chega como `SIGBUS` em toda thread que não é a principal do processo, e o ART passou a tratá-lo (`art/0013`). **A referência nula** numa chamada de método é comparada com zero, em vez de esperar o sinal. O modo restrito do ART saiu do build: ele desligava as verificações por sinal de referência nula e de pausa, que só o código compilado usa.

Os patches são o `art/0067` (as macros e as entradas), o `art/0068` (o nterp), o `art/0069` (o `gcstress`, que no macOS só coletava uma vez, e a verificação dos cartões) e o `art/0013` (os sinais).

## Como voltar ao interpretador em C++

O pacote abre todo app com `-Xusejit:false`. Um `-Xint` depois das opções do pacote desliga o nterp naquele processo:

```sh
# Um programa Java
saida/pacote/executar -Xint -cp ARQUIVO Classe

# Um app instalado
saida/pacote/apk-runtime executar PACOTE --janela -- -Xint \
  -cp /system/framework/servicos.jar apkruntime.servicos.ProcessoDoApp /data/app/PACOTE/base.apk
```

Os run-tests do ART rodam nos dois interpretadores a cada verificação local, para que a volta continue funcionando.

## Considered Options

- **Carregar a base da memória em cada uso** (`adrp` e `ldr`): recusada. São duas instruções a mais em cada leitura de objeto, e o `x20` já está livre.
- **Guardar o endereço inteiro nos registradores do DEX:** recusada. O nterp os guarda em 32 bits, e o coletor conta com isso.
- **Somar a base sem testar o nulo:** recusada no nterp. Um nulo viraria o começo da janela, e a verificação por sinal, que espera uma falha perto do endereço zero, deixaria de reconhecê-lo.
- **Versionar a montagem já convertida**, como no protótipo: recusada. Ela pararia de acompanhar o fonte do AOSP sem ninguém notar.
- **Continuar só com o interpretador em C++:** recusada pelo dono do projeto no portão P4, com as medidas do [estudo](../pesquisa/desempenho-do-java.md).

## Consequences

- O JIT parte da mesma regra e do mesmo registrador. Um coletor que mova objetos precisaria do `x20` de volta, e este ADR teria de ser revisto.
- Cada versão nova do Android traz mudanças na montagem, e a revisão é ponto a ponto. A [auditoria](../../evidencias/degrau-j/auditoria-das-referencias.md) lista os pontos, e `tests/degrau-j-java-mais-rapido/nterp/mutacoes.py` retira um de cada vez e mostra se os testes percebem.
- `-Xgc:gcstress` passa a coletar em cada ponto novo de alocação. Antes do `art/0069`, um teste com ele passava sem ter testado nada. Sozinho, ele não percebe um cartão que falta; com `preverify`, o ART confere os cartões antes de cada coleta, e é assim que os testes rodam.
- A regra e o registrador só valem no macOS (`ART_HEAP_REFERENCE_WINDOW`). No Linux e no Android a montagem é a do AOSP.

## Nota de 2026-12-28, depois do aceite

O JIT vem ligado por padrão desde esta data, por decisão do dono do projeto (DJ.11), e o pacote não abre mais os apps com `-Xusejit:false`. O nterp continua a ser onde todo método começa. Só com ele, sem o JIT, o app roda com `-Xusejit:false`. Os comandos com `-Xint`, acima, continuam a valer.
