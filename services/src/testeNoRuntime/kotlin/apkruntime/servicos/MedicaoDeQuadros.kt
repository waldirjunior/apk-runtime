// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.Handler
import android.os.HandlerThread
import android.view.FrameMetrics
import android.view.Window

/**
 * Os quadros que a janela recebe durante uma etapa de medição de um app. Imprime duas linhas por
 * etapa: `ETAPA`, com a duração e o instante de cada quadro entregue à janela, em milissegundos desde o
 * começo dela; e `custo_ETAPA`, com os milissegundos de cada quadro na thread de interface (entrada,
 * animação, layout e gravação) e no RenderThread (sincronização e desenho no Skia).
 */
class MedicaoDeQuadros(
    app: AppEmTeste,
) {
    private val custos = mutableListOf<Pair<Double, Double>>()

    init {
        val thread = HandlerThread("MedicaoDeQuadros").apply { start() }
        val ouvinte =
            Window.OnFrameMetricsAvailableListener { _, quadro, _ ->
                synchronized(custos) { custos += quadro.somaMs(DO_INTERFACE) to quadro.somaMs(DO_RENDER_THREAD) }
            }
        app.naPrincipal { app.atividade.window.addOnFrameMetricsAvailableListener(ouvinte, Handler(thread.looper)) }
    }

    /** Mede por [duracaoMs]; [passo], com o tempo desde o começo, roda uma vez a cada [PASSO_MS]. */
    fun durante(
        etapa: String,
        duracaoMs: Long,
        passo: (Long) -> Unit,
    ) {
        val instantes = mutableListOf<Double>()
        synchronized(custos) { custos.clear() }
        val inicio = System.nanoTime()
        var vistos = Hospedeiro.quadrosEntregues()
        var proximo = 0L
        while (true) {
            val agora = (System.nanoTime() - inicio) / 1e6
            if (agora >= duracaoMs) break
            if (agora >= proximo) {
                passo(proximo)
                proximo += PASSO_MS
            }
            val quadros = Hospedeiro.quadrosEntregues()
            repeat((quadros - vistos).toInt()) { instantes += agora }
            vistos = quadros
            Thread.sleep(1)
        }
        println("$etapa: $duracaoMs ${instantes.joinToString(" ") { "%.1f".format(it) }}")
        val medidos = synchronized(custos) { custos.toList() }
        println("custo_$etapa: ${medidos.joinToString(" ") { (naInterface, noRender) -> "%.2f/%.2f".format(naInterface, noRender) }}")
    }

    companion object {
        const val PASSO_MS = 16L
        private val DO_INTERFACE =
            intArrayOf(
                FrameMetrics.INPUT_HANDLING_DURATION,
                FrameMetrics.ANIMATION_DURATION,
                FrameMetrics.LAYOUT_MEASURE_DURATION,
                FrameMetrics.DRAW_DURATION,
            )
        private val DO_RENDER_THREAD = intArrayOf(FrameMetrics.SYNC_DURATION, FrameMetrics.COMMAND_ISSUE_DURATION)

        private fun FrameMetrics.somaMs(partes: IntArray): Double = partes.sumOf { getMetric(it) } / 1e6
    }
}
