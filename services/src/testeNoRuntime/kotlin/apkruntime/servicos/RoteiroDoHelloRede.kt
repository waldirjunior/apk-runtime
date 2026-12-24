// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.Process
import android.widget.TextView
import java.io.File

/**
 * O teste do app de rede do Degrau 6 (scripts/teste_rede.py), aberto pelo Instalador com a rede dos
 * testes: imprime o resultado de cada prova do app, mede a CPU do processo parado com uma conexão
 * aberta, muda a rede e imprime os avisos que ele recebeu, com o do fim dessa conexão. Fecha a janela no
 * fim.
 *
 * Argumentos: o APK da Instalação e por quantos segundos medir.
 */
object RoteiroDoHelloRede {
    private const val AVISOS = 0
    private const val PROVAS = 1
    private const val FIM = "fim"
    private const val ABERTO = "WebSocket que fica aberto: aberto"

    /** O tempo para o que o app fez por último, como o fim de uma conexão, sair do caminho. */
    private const val ASSENTAR_MS = 3000L

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val segundos = argumentos[1].toLong()
        AppEmTeste.rodar(File(argumentos[0])) {
            esperar("o fim das provas") { linhas(PROVAS).lastOrNull() == FIM }
            naPrincipal { linhas(PROVAS) }.forEach { println("prova: $it") }

            Thread.sleep(ASSENTAR_MS)
            val antes = Process.getElapsedCpuTime()
            Thread.sleep(segundos * 1000)
            println("medida: CPU parado com um WebSocket aberto: ${Process.getElapsedCpuTime() - antes} ms em $segundos s")

            Rede.sintetizar("lo0", Rede.Transporte.WIFI, tarifada = true)
            esperar("a rede tarifada") { linhas(AVISOS).lastOrNull() == "rede por Wi-Fi, tarifada" }
            Rede.sintetizarQueda()
            esperar("a queda da rede") { linhas(AVISOS).lastOrNull() == "rede perdida" }
            if (naPrincipal { ABERTO in linhas(PROVAS) }) {
                esperar("o fim da conexão aberta") { linhas(PROVAS).last() != FIM }
                println("perda: ${naPrincipal { linhas(PROVAS).last() }}")
            }
            Rede.sintetizar("lo0", Rede.Transporte.CABO, tarifada = false)
            esperar("a volta da rede") { linhas(AVISOS).lastOrNull() == "rede por outra, livre" }
            naPrincipal { linhas(AVISOS) }.forEach { println("aviso: $it") }
            Hospedeiro.sintetizarFechar(sair = false)
            Thread.sleep(Long.MAX_VALUE)
        }
    }

    private fun AppEmTeste.linhas(qual: Int): List<String> = (layout.getChildAt(qual) as TextView).text.lines().filter(String::isNotEmpty)
}
