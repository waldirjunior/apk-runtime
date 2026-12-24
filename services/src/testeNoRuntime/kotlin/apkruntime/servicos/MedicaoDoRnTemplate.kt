// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.SystemClock
import android.view.View
import apkruntime.servicos.RoteiroDoRnTemplate.esperarTela
import apkruntime.servicos.RoteiroDoRnTemplate.vista
import java.io.File
import kotlin.math.sin

/**
 * A fluidez e o repouso com a janela coberta do rn-template (Degrau 3, D3.9), para
 * tests/degrau-3-react-native/medir_degrau_3.py. Imprime as etapas "rolagem" e "animacao"
 * ([MedicaoDeQuadros]) e "coberta", quando o app está parado com a janela coberta. Depois do minuto em
 * que quem mede lê a CPU, ainda coberta, cada clique no contador começa um temporizador de 1 s, e o app
 * escreve no log quanto ele levou.
 *
 * Argumentos: o APK da Instalação e, para medir noutra janela, o tamanho dela em pontos (`1440x850`).
 */
object MedicaoDoRnTemplate {
    private const val DURACAO_MS = 10_000L
    private const val COBERTA_MS = 65_000L
    private const val TEMPORIZADORES = 12

    /** Não é múltiplo da batida lenta: cada temporizador começa num ponto diferente dela. */
    private const val ENTRE_TEMPORIZADORES_MS = 1_370L

    /** O dedo no trackpad: vai e volta, com esta velocidade no meio do movimento. */
    private const val PONTOS_POR_PASSO = 40.0
    private const val VAI_E_VOLTA_MS = 4_000.0

    private fun AppEmTeste.medir(tamanho: String?) {
        esperarTela()
        esperarParada(0)
        tamanho?.split('x')?.map(String::toDouble)?.let { (largura, altura) ->
            Hospedeiro.sintetizarTamanho(largura, altura)
            esperar("a janela no tamanho novo") { Tela.larguraPx == (largura * Tela.densidadeDpi / 160).toInt() }
            esperarParada(0)
        }
        val medicao = MedicaoDeQuadros(this)
        val ponto = Tela.densidadeDpi / 160.0
        val lista = caixa(vista("lista"))
        val (x, y) = lista.exactCenterX() / ponto to lista.exactCenterY() / ponto
        medicao.durante("rolagem", DURACAO_MS) {
            val velocidade = sin(it / VAI_E_VOLTA_MS * 2 * Math.PI)
            Hospedeiro.sintetizarRolagem(x, y, 0.0, -PONTOS_POR_PASSO * velocidade, trackpad = true)
        }
        esperarParada(0)

        val botao: View = vista("animacao")
        clicar(caixa(botao))
        SystemClock.sleep(500)
        medicao.durante("animacao", DURACAO_MS) {}
        clicar(caixa(botao))
        esperarParada(0)

        val contador = caixa(vista("contador"))
        Hospedeiro.sintetizarCoberta(true)
        println("coberta")
        SystemClock.sleep(COBERTA_MS)
        repeat(TEMPORIZADORES) {
            clicar(contador)
            SystemClock.sleep(ENTRE_TEMPORIZADORES_MS)
        }
        Hospedeiro.sintetizarFechar(sair = false)
        Thread.sleep(Long.MAX_VALUE)
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) { medir(argumentos.getOrNull(1)) }
    }
}
