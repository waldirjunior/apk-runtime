// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.ActivityThread
import android.app.Application
import android.app.IApplicationThread
import android.content.res.Configuration
import android.graphics.Rect
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import apkruntime.servicos.Hospedeiro.AcaoDoBotao
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.system.exitProcess

/**
 * O app aberto no Runtime por um teste, com o hospedeiro de janela, e o roteiro do teste numa thread
 * própria: a thread de interface fica livre para o app, e o roteiro lê e muda as Views por
 * [naPrincipal]. Uma falha em qualquer das duas termina o processo com 1 e a pilha na saída de erro.
 */
class AppEmTeste private constructor(
    private val ficha: IBinder,
) {
    /** A Activity do app: outra depois de recriada. */
    val atividade: Activity get() = checkNotNull(ActivityThread.currentActivityThread().getActivity(ficha))

    /** A primeira View do layout do app, com o texto, o botão e o campo do hello-kotlin. */
    val layout: ViewGroup
        get() =
            atividade.window.decorView
                .findViewById<ViewGroup>(android.R.id.content)
                .getChildAt(0) as ViewGroup

    /** Roda o bloco na thread de interface e devolve o resultado. */
    fun <T> naPrincipal(bloco: () -> T): T {
        var resultado: Result<T>? = null
        val rodou = CountDownLatch(1)
        principal.post {
            resultado = runCatching(bloco)
            rodou.countDown()
        }
        check(rodou.await(PRAZO_MS, TimeUnit.MILLISECONDS)) { "a thread de interface não respondeu em $PRAZO_MS ms" }
        return resultado!!.getOrThrow()
    }

    /** Espera a condição, olhada na thread de interface. */
    fun esperar(
        oQue: String,
        condicao: () -> Boolean,
    ) {
        val limite = SystemClock.uptimeMillis() + PRAZO_MS
        while (!naPrincipal(condicao)) {
            check(SystemClock.uptimeMillis() < limite) { "não aconteceu em $PRAZO_MS ms: $oQue" }
            Thread.sleep(INTERVALO_MS)
        }
    }

    /**
     * Espera ao menos [minimo] quadros entregues à janela desde o início e nenhum novo por
     * [semQuadroMs]; devolve quantos foram.
     */
    fun esperarParada(
        minimo: Long,
        semQuadroMs: Long = SEM_QUADRO_MS,
    ): Long {
        val limite = SystemClock.uptimeMillis() + PRAZO_MS
        var visto = Hospedeiro.quadrosEntregues()
        var desde = SystemClock.uptimeMillis()
        while (true) {
            val agora = SystemClock.uptimeMillis()
            val quadros = Hospedeiro.quadrosEntregues()
            if (quadros != visto) {
                visto = quadros
                desde = agora
            }
            if (quadros >= minimo && agora - desde >= semQuadroMs) return quadros
            check(agora < limite) { "a janela não parou: $quadros quadros, esperava ao menos $minimo" }
            Thread.sleep(INTERVALO_MS)
        }
    }

    /** O botão esquerdo do mouse num ponto da janela, em pixels. */
    fun botao(
        acao: AcaoDoBotao,
        x: Int,
        y: Int,
    ) {
        val pontos = Tela.densidadeDpi / 160.0
        Hospedeiro.sintetizarBotao(acao, x / pontos, y / pontos)
    }

    fun clicar(
        x: Int,
        y: Int,
    ) {
        botao(AcaoDoBotao.APERTA, x, y)
        botao(AcaoDoBotao.SOLTA, x, y)
    }

    fun clicar(alvo: Rect) = clicar(alvo.centerX(), alvo.centerY())

    /** Um texto digitado letra por letra, cada uma já composta com o acento, como o sistema entrega. */
    fun digitar(texto: String) {
        for (letra in texto) {
            for (apertada in listOf(true, false)) Hospedeiro.sintetizarTecla(apertada, SEM_POSICAO, letra.toString())
        }
    }

    /** A área da View na janela, em pixels. */
    fun caixa(vista: View): Rect =
        naPrincipal {
            val local = IntArray(2).also { vista.getLocationInWindow(it) }
            Rect(local[0], local[1], local[0] + vista.width, local[1] + vista.height)
        }

    /** O que a janela mostra é o quadro da Activity, pixel a pixel: nem esticado, nem cortado. */
    fun conferirFoto() {
        esperarParada(0)
        val (vista, entregue) = Hospedeiro.fotografar() to Hospedeiro.ultimoQuadro()!!
        check(vista.width == entregue.width && vista.height == entregue.height) {
            "a janela mostra ${vista.width}x${vista.height}, e o quadro é de ${entregue.width}x${entregue.height}"
        }
        check(vista.sameAs(entregue)) { "a janela não mostra o quadro de ${entregue.width}x${entregue.height} que o app entregou" }
    }

    companion object {
        const val PRAZO_MS = 30_000L

        /** O código virtual de uma tecla que produz texto e não tem posição que importe (kVK_ISO_Section). */
        const val SEM_POSICAO = 0x0a
        private const val INTERVALO_MS = 4L
        private const val SEM_QUADRO_MS = 300L

        private val principal by lazy { Handler(Looper.getMainLooper()) }

        /**
         * Abre o app do APK e roda o roteiro quando a Activity está retomada e ociosa e a janela
         * parou depois do primeiro quadro. O processo termina com 0 no fim do roteiro.
         * [aoCriarAplicacao] roda antes de qualquer Activity do app.
         */
        fun rodar(
            apk: File,
            aoCriarAplicacao: (Application) -> Unit = {},
            roteiro: AppEmTeste.() -> Unit,
        ): Nothing {
            checkNotNull(Hospedeiro.tela) { "o processo não tem hospedeiro de janela: rode pelo processo-do-app" }
            Thread.setDefaultUncaughtExceptionHandler { _, erro -> terminar(erro) }
            ProcessoDoApp.preparar(apk) { lido, configuracao, tarefas ->
                Atividades(lido, configuracao, tarefas, aoCriarAplicacao, roteiro)
            }
            ProcessoDoApp.executar()
        }

        private fun terminar(erro: Throwable?): Nothing {
            if (erro != null) {
                System.err.println("FALHA: $erro")
                erro.printStackTrace()
            }
            System.out.flush()
            exitProcess(if (erro == null) 0 else 1)
        }
    }

    private class Atividades(
        apk: ApkLido,
        configuracao: Configuration,
        private val tarefas: ServicoDeTarefas,
        private val aoCriarAplicacao: (Application) -> Unit,
        private val roteiro: AppEmTeste.() -> Unit,
    ) : ServicoDeAtividades(apk, configuracao, tarefas) {
        override fun finishAttachApplication(
            startSeq: Long,
            timestampApplicationOnCreateNs: Long,
        ) {
            aoCriarAplicacao(ActivityThread.currentApplication())
            super.finishAttachApplication(startSeq, timestampApplicationOnCreateNs)
        }

        override fun attachApplication(
            app: IApplicationThread,
            startSeq: Long,
        ) {
            super.attachApplication(app, startSeq)
            Looper.myQueue().addIdleHandler { !comecar() }
            principal.postDelayed({
                if (!comecou) terminar(IllegalStateException("a Activity não ficou pronta em $PRAZO_MS ms"))
            }, PRAZO_MS)
        }

        private var comecou = false

        private fun comecar(): Boolean {
            val ficha = tarefas.controlador.fichas().firstOrNull() ?: return false
            if (tarefas.controlador.estado(ficha) != ControladorDeAtividade.Estado.OCIOSA) return false
            val atividade = ActivityThread.currentActivityThread().getActivity(ficha) ?: return false
            if (!atividade.window.decorView.isLaidOut) return false
            comecou = true
            Thread({
                terminar(
                    runCatching {
                        AppEmTeste(ficha).apply {
                            esperarParada(1)
                            roteiro()
                        }
                    }.exceptionOrNull(),
                )
            }, "roteiro").start()
            return true
        }
    }
}
