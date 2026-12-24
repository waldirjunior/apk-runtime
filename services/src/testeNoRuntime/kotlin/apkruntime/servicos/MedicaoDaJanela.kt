// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.ActivityThread
import android.app.Application
import android.content.res.Configuration
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.SystemClock
import android.view.FrameMetrics
import android.view.Window
import java.io.File
import kotlin.system.exitProcess

/**
 * Medição da janela do app (Degrau 1, medir-degrau-1.sh), dentro do Runtime, com o hospedeiro de
 * janela: imprime "primeiro quadro entregue" no momento em que o primeiro quadro chega à janela
 * (uma thread olha a contagem de quadros a cada milissegundo), para quem mede de fora o tempo desde
 * a linha de comando; depois, com a Activity ociosa, o tempo do primeiro quadro e de [REDESENHOS]
 * redesenhos da janela inteira, separados em desenho no Skia (a emissão dos comandos de desenho no
 * RenderThread, do tirar o buffer até o fim do desenho) e entrega à janela (do fim do desenho ao
 * fim da entrega do buffer), pelas métricas de quadro do framework (FrameMetrics); fica parado no
 * Looper até ler "encerrar".
 */
object MedicaoDaJanela {
    private const val REDESENHOS = 5
    private const val PRAZO_MS = 30_000L
    private val principal by lazy { Handler(Looper.getMainLooper()) }
    private val metricas = mutableListOf<FrameMetrics>()
    private val trava = Object()

    private class AtividadesDaMedicao(
        apk: ApkLido,
        configuracao: Configuration,
        tarefas: ServicoDeTarefas,
    ) : ServicoDeAtividades(apk, configuracao, tarefas) {
        override fun finishAttachApplication(
            startSeq: Long,
            timestampApplicationOnCreateNs: Long,
        ) {
            observarQuadros(ActivityThread.currentApplication())
            super.finishAttachApplication(startSeq, timestampApplicationOnCreateNs)
        }
    }

    private fun observarQuadros(aplicacao: Application) {
        val thread = HandlerThread("MedicaoDaJanela").apply { start() }
        val ouvinte =
            Window.OnFrameMetricsAvailableListener { _, quadro, _ ->
                synchronized(trava) {
                    metricas += FrameMetrics(quadro)
                    trava.notifyAll()
                }
            }
        aplicacao.registerActivityLifecycleCallbacks(
            object : Application.ActivityLifecycleCallbacks {
                override fun onActivityPostCreated(
                    atividade: Activity,
                    estado: Bundle?,
                ) {
                    atividade.window.addOnFrameMetricsAvailableListener(ouvinte, Handler(thread.looper))
                    principal.post { esperarAtividade(atividade) }
                }

                override fun onActivityCreated(
                    atividade: Activity,
                    estado: Bundle?,
                ) {}

                override fun onActivityStarted(atividade: Activity) {}

                override fun onActivityResumed(atividade: Activity) {}

                override fun onActivityPaused(atividade: Activity) {}

                override fun onActivityStopped(atividade: Activity) {}

                override fun onActivitySaveInstanceState(
                    atividade: Activity,
                    estado: Bundle,
                ) {}

                override fun onActivityDestroyed(atividade: Activity) {}
            },
        )
    }

    private fun ms(nanossegundos: Long): String = "%.1f".format(nanossegundos / 1e6)

    private fun descrever(quadro: FrameMetrics): String =
        "desenho no Skia ${ms(quadro.getMetric(FrameMetrics.COMMAND_ISSUE_DURATION))} ms, " +
            "entrega à janela ${ms(quadro.getMetric(FrameMetrics.SWAP_BUFFERS_DURATION))} ms, " +
            "gravação na thread de interface ${ms(quadro.getMetric(FrameMetrics.DRAW_DURATION))} ms, " +
            "total ${ms(quadro.getMetric(FrameMetrics.TOTAL_DURATION))} ms"

    /** Espera, sem bloquear a thread principal, até haver [quantos] quadros medidos. */
    private fun quandoMedidos(
        quantos: Int,
        depois: () -> Unit,
    ) {
        val limite = SystemClock.uptimeMillis() + PRAZO_MS
        lateinit var olhar: Runnable
        olhar =
            Runnable {
                val medidos = synchronized(trava) { metricas.size }
                when {
                    medidos >= quantos -> {
                        depois()
                    }

                    SystemClock.uptimeMillis() > limite -> {
                        System.err.println("FALHA: $medidos quadros medidos, esperava $quantos")
                        exitProcess(1)
                    }

                    else -> {
                        principal.postDelayed(olhar, 5)
                    }
                }
            }
        principal.post(olhar)
    }

    private fun esperarAtividade(atividade: Activity) {
        quandoMedidos(1) {
            val primeiro = synchronized(trava) { metricas.first() }
            check(primeiro.getMetric(FrameMetrics.FIRST_DRAW_FRAME) == 1L) { "o primeiro quadro medido não é o primeiro" }
            println("ok primeiro quadro: ${descrever(primeiro)}")
            redesenhar(atividade, 0)
        }
    }

    private fun redesenhar(
        atividade: Activity,
        feitos: Int,
    ) {
        if (feitos == REDESENHOS) {
            val redesenhos = synchronized(trava) { metricas.takeLast(REDESENHOS) }
            val mediana = redesenhos.sortedBy { it.getMetric(FrameMetrics.TOTAL_DURATION) }[REDESENHOS / 2]
            println("ok redesenho da janela inteira, mediano de $REDESENHOS: ${descrever(mediana)}")
            esperarEncerrar()
            return
        }
        val antes = synchronized(trava) { metricas.size }
        // O decorView inteiro invalidado: o quadro redesenha a janela toda no Skia.
        atividade.window.decorView.invalidate()
        quandoMedidos(antes + 1) { principal.postDelayed({ redesenhar(atividade, feitos + 1) }, 100) }
    }

    private fun esperarEncerrar() {
        Thread {
            val linha = readlnOrNull()
            principal.post { exitProcess(if (linha == "encerrar") 0 else 1) }
        }.apply {
            isDaemon = true
            start()
        }
        println("ok parado no Looper da thread principal")
        System.out.flush()
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        checkNotNull(Hospedeiro.tela) { "o processo não tem hospedeiro de janela: rode pelo processo-do-app" }
        Thread {
            while (Hospedeiro.quadrosEntregues() == 0L) Thread.sleep(1)
            println("primeiro quadro entregue")
            System.out.flush()
        }.apply {
            isDaemon = true
            start()
        }
        ProcessoDoApp.preparar(File(argumentos[0]), ::AtividadesDaMedicao)
        ProcessoDoApp.executar()
    }
}
