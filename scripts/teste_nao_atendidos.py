# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes do gerador das classes base dos serviços falsos (compilacao/ferramentas/nao_atendidos.py):
a leitura das assinaturas genéricas dos arquivos de classe em tipos Java e o fonte gerado."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import arquivo_de_classe as ac
import nao_atendidos as na

ABSTRATO_PUBLICO = 0x0401


def metodo(
    nome: str, descritor: str, assinatura: str | None = None, acesso: int = ABSTRATO_PUBLICO
):
    return ac.Membro(False, nome, descritor, acesso, None, assinatura)


def classe(nome: str, membros: tuple[ac.Membro, ...], acesso: int) -> ac.Classe:
    return ac.Classe(
        nome, "java/lang/Object", (), acesso, None, membros, frozenset(), (), frozenset()
    )


class Assinaturas(unittest.TestCase):
    def tipos(self, descritor: str, assinatura: str | None = None):
        return na.tipos_do_metodo(metodo("m", descritor, assinatura))

    def test_descritor_sem_genericos(self) -> None:
        self.assertEqual(
            self.tipos("(Landroid/app/IApplicationThread;J[I[[Ljava/lang/String;Z)V"),
            (
                [],
                [
                    "android.app.IApplicationThread",
                    "long",
                    "int[]",
                    "java.lang.String[][]",
                    "boolean",
                ],
                "void",
            ),
        )

    def test_classe_aninhada(self) -> None:
        self.assertEqual(
            self.tipos("()Landroid/app/ActivityManager$MemoryInfo;"),
            ([], [], "android.app.ActivityManager.MemoryInfo"),
        )

    def test_genericos_e_curingas(self) -> None:
        self.assertEqual(
            self.tipos(
                "(Ljava/util/Map;Ljava/util/List;)Ljava/util/List;",
                "(Ljava/util/Map<Ljava/lang/String;+Landroid/os/IBinder;>;Ljava/util/List<*>;)"
                "Ljava/util/List<-Ljava/lang/Integer;>;^Landroid/os/RemoteException;",
            ),
            (
                [],
                [
                    "java.util.Map<java.lang.String, ? extends android.os.IBinder>",
                    "java.util.List<?>",
                ],
                "java.util.List<? super java.lang.Integer>",
            ),
        )

    def test_parametro_de_tipo_e_classe_interna_generica(self) -> None:
        self.assertEqual(
            self.tipos(
                "(Ljava/lang/Object;)Lp/Fora$Dentro;",
                "<T::Ljava/lang/Comparable<TT;>;U:Ljava/lang/Object;>(TT;)Lp/Fora<TU;>.Dentro<[TT;>;",
            ),
            (["T extends java.lang.Comparable<T>", "U"], ["T"], "p.Fora<U>.Dentro<T[]>"),
        )

    def test_assinatura_incompleta(self) -> None:
        with self.assertRaises(na.ErroDeAssinatura):
            self.tipos("(I")


class Geracao(unittest.TestCase):
    def test_classe_gerada(self) -> None:
        interface = classe(
            "android/os/IExemplo",
            (
                metodo("asBinder", "()Landroid/os/IBinder;"),
                metodo("pedir", "(Ljava/util/List;)I", "(Ljava/util/List<Ljava/lang/String;>;)I"),
                metodo("DESCRITOR", "()V", acesso=0x0009),
            ),
            0x0601,
        )
        stub = classe(
            "android/os/IExemplo$Stub",
            (
                metodo("<init>", "()V", acesso=0x0001),
                metodo("<init>", "(Landroid/os/PermissionEnforcer;)V", acesso=0x0001),
                metodo("<init>", "(I)V", acesso=0x0002),
                metodo("asBinder", "()Landroid/os/IBinder;", acesso=0x0001),
            ),
            0x0421,
        )
        self.assertEqual(
            na.gerar(interface, stub),
            """\
package apkruntime.servicos.gerado;

/** Gerado por compilacao/ferramentas/nao_atendidos.py a partir de android.os.IExemplo. */
@SuppressWarnings({"deprecation", "removal"})
public abstract class IExemploNaoAtendido extends android.os.IExemplo.Stub {

    protected IExemploNaoAtendido() {
        super();
    }

    protected IExemploNaoAtendido(android.os.PermissionEnforcer a0) {
        super(a0);
    }

    @Override
    public int pedir(java.util.List<java.lang.String> a0) {
        throw apkruntime.servicos.NaoAtendido.falha("android.os.IExemplo", "pedir");
    }
}
""",
        )

    def test_interface_sem_stub_e_de_dentro_de_outra(self) -> None:
        interface = classe(
            "p/Fora$Dentro",
            (metodo("pedir", "(I)V"), metodo("comCorpo", "()V", acesso=0x0001)),
            0x0601,
        )
        self.assertEqual(
            na.gerar(interface, None, "q.gerado"),
            """\
package q.gerado;

/** Gerado por compilacao/ferramentas/nao_atendidos.py a partir de p.Fora.Dentro. */
@SuppressWarnings({"deprecation", "removal"})
public abstract class DentroNaoAtendido implements p.Fora.Dentro {

    @Override
    public void pedir(int a0) {
        throw apkruntime.servicos.NaoAtendido.falha("p.Fora.Dentro", "pedir");
    }
}
""",
        )

    def test_classe_abstrata(self) -> None:
        abstrata = classe(
            "p/Ajustes",
            (
                metodo("<init>", "()V", acesso=0x0001),
                metodo("ler", "()Z", acesso=0x0404),
                metodo("comCorpo", "()V", acesso=0x0001),
            ),
            0x0421,
        )
        fonte = na.gerar(abstrata, None)
        self.assertIn("public abstract class AjustesNaoAtendido extends p.Ajustes {", fonte)
        self.assertIn("    protected boolean ler() {", fonte)
        self.assertNotIn("comCorpo", fonte)

    def test_so_interface(self) -> None:
        nao_interface = classe("p/C", (), 0x0001)
        with self.assertRaises(na.ErroDeAssinatura):
            na.gerar(nao_interface, nao_interface)


if __name__ == "__main__":
    unittest.main()
