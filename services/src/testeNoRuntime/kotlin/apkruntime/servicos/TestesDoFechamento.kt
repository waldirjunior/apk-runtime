// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.SystemClock
import java.io.File
import java.util.concurrent.CountDownLatch

/**
 * Teste do fim do app (Degrau 1, D1.10), dentro do Runtime, com o hospedeiro de janela: aberto o
 * app, pede o fim dele e não faz mais nada; quem termina o processo é o próprio app, ou o prazo da
 * camada de hospedeiro. Quem chama confere os marcadores do ciclo de vida, a preferência gravada no
 * onStop, o código de saída e o tempo. Uma exceção não tratada do app também é um fim.
 *
 * Argumentos: o APK da Instalação e como o fim é pedido.
 */
object TestesDoFechamento {
    private enum class Pedido {
        /** O botão de fechar da janela. */
        JANELA,

        /** Sair do app (Cmd+Q). */
        SAIR,

        /** A própria Activity, por finish(). */
        ACTIVITY,

        /** Quem chama manda SIGTERM ao processo. */
        SINAL,

        /** Uma exceção que o app não trata, na thread de interface. */
        EXCECAO,

        /** O botão de fechar, com a thread de interface parada. */
        PARADA,
    }

    private fun AppEmTeste.roteiro(pedido: Pedido) {
        if (pedido == Pedido.PARADA) {
            val parou = CountDownLatch(1)
            atividade.window.decorView.post {
                parou.countDown()
                SystemClock.sleep(Long.MAX_VALUE)
            }
            parou.await()
        }
        println("fim pedido: $pedido")
        when (pedido) {
            Pedido.JANELA, Pedido.PARADA -> {
                Hospedeiro.sintetizarFechar(sair = false)
            }

            Pedido.SAIR -> {
                Hospedeiro.sintetizarFechar(sair = true)
            }

            Pedido.ACTIVITY -> {
                naPrincipal { atividade.finish() }
            }

            Pedido.SINAL -> {
                Unit
            }

            Pedido.EXCECAO -> {
                ProcessoDoApp.terminarNaExcecaoNaoTratada()
                atividade.window.decorView.post { error("do app") }
            }
        }
        Thread.sleep(Long.MAX_VALUE)
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) { roteiro(Pedido.valueOf(argumentos[1])) }
    }
}
