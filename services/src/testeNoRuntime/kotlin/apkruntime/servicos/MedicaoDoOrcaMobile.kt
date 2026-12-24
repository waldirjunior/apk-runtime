// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.BitmapFactory
import android.os.SystemClock
import android.util.Log
import apkruntime.servicos.RoteiroDoOrcaMobile.areaDe
import apkruntime.servicos.RoteiroDoOrcaMobile.esperarTexto
import apkruntime.servicos.RoteiroDoOrcaMobile.tocar
import apkruntime.servicos.RoteiroDoOrcaMobile.voltarDe
import java.io.File

/**
 * As medições do Orca Mobile oficial (Degrau 5, D5.10), para
 * tests/degrau-5-orca-tela-inicial/medir_degrau_5.py. `abertura` escreve no log o instante em que a
 * janela recebe o primeiro quadro igual à imagem de referência da tela inicial, que é a tela completa,
 * e não o fundo nem a abertura do app. `uso` imprime as etapas ([MedicaoDeQuadros]) "rolagem", em
 * Settings, e "transicao", uma por página que entra ou sai; e "coberta", com o app parado e a janela
 * coberta.
 *
 * Argumentos: o APK da Instalação, `abertura` ou `uso` e, na abertura, a pasta das imagens.
 */
object MedicaoDoOrcaMobile {
    private const val ETIQUETA = "OrcaMobile"
    private const val DURACAO_MS = 10_000L
    private const val COBERTA_MS = 65_000L
    private const val TRANSICOES = 10
    private const val TRANSICAO_MS = 1_500L

    /**
     * O dedo no trackpad: vai e volta em velocidade constante, sem chegar ao fim de Settings, que é curta.
     * Com 4 pontos ela chegava, e cada volta tinha dois quadros sem nada novo a mostrar.
     */
    private const val PONTOS_POR_PASSO = 3.0
    private const val IDA_MS = 480L

    /** Compara cada quadro novo com a referência até um ser igual; roda desde antes da primeira Activity. */
    private fun vigiarATelaCompleta(referencias: File) {
        Thread({
            val nome = "orca-inicial-${Tela.larguraPx}x${Tela.alturaPx}.png"
            val referencia = checkNotNull(BitmapFactory.decodeFile(File(referencias, nome).path)) { "sem $nome" }
            var vistos = 0L
            while (true) {
                val quadros = Hospedeiro.quadrosEntregues()
                if (quadros != vistos) {
                    vistos = quadros
                    if (Hospedeiro.ultimoQuadro()?.sameAs(referencia) == true) break
                }
                Thread.sleep(1)
            }
            Log.i(ETIQUETA, "tela inicial completa no quadro $vistos")
        }, "tela completa").start()
    }

    private fun AppEmTeste.uso() {
        esperarTexto("Connect your computer")
        tocar("Settings")
        esperarTexto("Default agent view")
        esperarParada(0)
        val medicao = MedicaoDeQuadros(this)
        val ponto = Tela.densidadeDpi / 160.0
        val (x, y) = Tela.larguraPx / 2 / ponto to Tela.alturaPx / 2 / ponto
        medicao.durante("rolagem", DURACAO_MS) {
            val sentido = if (it / IDA_MS % 2 == 0L) -1 else 1
            Hospedeiro.sintetizarRolagem(x, y, 0.0, sentido * PONTOS_POR_PASSO, trackpad = true)
        }
        esperarParada(0)
        repeat(TRANSICOES) {
            for (alvo in listOf("Voice", "Back")) {
                val area = areaDe(alvo)
                medicao.durante("transicao", TRANSICAO_MS) { instante -> if (instante == 0L) clicar(area) }
            }
        }
        voltarDe("Settings", "Connect your computer")
        esperarParada(0)
        Hospedeiro.sintetizarCoberta(true)
        println("coberta")
        SystemClock.sleep(COBERTA_MS)
        Hospedeiro.sintetizarFechar(sair = false)
        Thread.sleep(Long.MAX_VALUE)
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val apk = File(argumentos[0])
        when (argumentos[1]) {
            "abertura" -> AppEmTeste.rodar(apk, { vigiarATelaCompleta(File(argumentos[2])) }) { Thread.sleep(Long.MAX_VALUE) }
            "uso" -> AppEmTeste.rodar(apk) { uso() }
            else -> error("medida desconhecida: ${argumentos[1]}")
        }
    }
}
