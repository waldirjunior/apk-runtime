// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Bitmap
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import android.webkit.ConsoleMessage
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import java.io.InputStream
import java.util.concurrent.CompletableFuture
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/**
 * Um WebView de teste por cima das Views do app: serve as páginas dadas, anota cada retorno do WebViewClient e do
 * WebChromeClient numa fila de textos e dá ao roteiro o jeito de esperar por eles.
 */
internal class PaginaDeTeste(
    private val app: AppEmTeste,
    preparar: WebView.() -> Unit = { settings.javaScriptEnabled = true },
) {
    /** O que responder a cada endereço; o que não está aqui não é interceptado. */
    val respostas = java.util.concurrent.ConcurrentHashMap<String, (WebResourceRequest) -> WebResourceResponse?>()
    private val documentos = LinkedBlockingQueue<WebResourceRequest>()
    private val retornos = LinkedBlockingQueue<String>()

    @Volatile var cancelar: (WebResourceRequest) -> Boolean = { false }

    /** O que fazer com a resposta que onCreateWindow espera; ela é sempre recusada. */
    @Volatile var aoPedirJanela: (android.os.Message) -> Unit = {}

    /** O que getTitle dizia dentro do último onPageFinished. */
    @Volatile var tituloNoFim: String? = null
        private set

    val vista: WebView =
        app.naPrincipal {
            WebView(app.atividade).apply {
                preparar()
                webViewClient = Cliente()
                webChromeClient = Navegador()
                app.atividade.addContentView(this, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
            }
        }

    fun fechar() =
        naPrincipal {
            (parent as ViewGroup).removeView(this)
            destroy()
        }

    fun servir(
        endereco: String,
        corpo: String,
        tipo: String = "text/html",
    ) {
        respostas[endereco] = { resposta(corpo.byteInputStream(), tipo) }
    }

    fun <T> naPrincipal(bloco: WebView.() -> T): T = app.naPrincipal { vista.bloco() }

    /** Carrega o endereço e espera a página terminar. */
    fun carregar(endereco: String) {
        naPrincipal { loadUrl(endereco) }
        esperar("terminou $endereco")
    }

    /** Espera o retorno que começa com as palavras dadas, deixando passar os outros que vêm antes dele. */
    fun esperar(retorno: String): String {
        val vistos = mutableListOf<String>()
        while (true) {
            val obtido = retornos.poll(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)
            checkNotNull(obtido) { "não veio \"$retorno\"; vieram $vistos" }
            if (obtido == retorno || obtido.startsWith("$retorno ")) return obtido
            vistos += obtido
        }
    }

    /** A requisição do documento da última carga, que já terminou. */
    fun ultimoDocumento(): WebResourceRequest = mutableListOf<WebResourceRequest>().also(documentos::drainTo).last()

    fun anotar(retorno: String) = retornos.put(retorno)

    /** Os retornos que chegaram e ninguém esperou. */
    fun retornosPendentes(): List<String> = mutableListOf<String>().also(retornos::drainTo)

    fun avaliar(script: String): String {
        val resultado = CompletableFuture<String>()
        naPrincipal { evaluateJavascript(script, resultado::complete) }
        return resultado.get(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)
    }

    fun esperarNaPagina(
        script: String,
        esperado: String,
    ) {
        val limite = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(AppEmTeste.PRAZO_MS)
        while (true) {
            val obtido = avaliar(script)
            if (obtido == esperado) return
            check(System.nanoTime() < limite) { "$script deu $obtido, esperava $esperado" }
            Thread.sleep(INTERVALO_MS)
        }
    }

    /**
     * Um clique no meio da página, depois do primeiro quadro com conteúdo do documento dela: até ele, o
     * Chromium descarta a entrada, que seria para uma página que o usuário ainda não vê. Uma página em
     * branco não serve.
     */
    fun clicar() {
        avaliar("requestAnimationFrame(() => requestAnimationFrame(() => { window.pintada = true })); 0")
        esperarNaPagina("window.pintada", "true")
        app.clicar(app.caixa(vista))
    }

    private inner class Cliente : WebViewClient() {
        override fun shouldInterceptRequest(
            view: WebView,
            request: WebResourceRequest,
        ): WebResourceResponse? {
            if (request.isForMainFrame) documentos.put(request)
            return respostas[request.url.toString()]?.invoke(request)
        }

        override fun shouldOverrideUrlLoading(
            view: WebView,
            request: WebResourceRequest,
        ): Boolean {
            anotar("navegar ${request.url} gesto=${request.hasGesture()} principal=${request.isForMainFrame}")
            return cancelar(request)
        }

        override fun onPageStarted(
            view: WebView,
            url: String,
            favicon: Bitmap?,
        ) = anotar("começou $url")

        override fun onPageFinished(
            view: WebView,
            url: String,
        ) {
            tituloNoFim = view.title
            anotar("terminou $url")
        }

        override fun doUpdateVisitedHistory(
            view: WebView,
            url: String,
            isReload: Boolean,
        ) = anotar("histórico $url recarga=$isReload")

        override fun onReceivedError(
            view: WebView,
            request: WebResourceRequest,
            error: WebResourceError,
        ) = anotar("erro ${error.errorCode} ${request.url} principal=${request.isForMainFrame} ${error.description}")

        override fun onReceivedHttpError(
            view: WebView,
            request: WebResourceRequest,
            errorResponse: WebResourceResponse,
        ) = anotar("http ${errorResponse.statusCode} ${request.url}")

        override fun onRenderProcessGone(
            view: WebView,
            detail: RenderProcessGoneDetail,
        ): Boolean {
            anotar("processo acabou, caiu=${detail.didCrash()}")
            return true
        }
    }

    private inner class Navegador : WebChromeClient() {
        override fun onProgressChanged(
            view: WebView,
            newProgress: Int,
        ) = anotar("progresso $newProgress")

        override fun onConsoleMessage(consoleMessage: ConsoleMessage): Boolean {
            with(consoleMessage) { anotar("console ${messageLevel()} ${message()} ${sourceId()}:${lineNumber()}") }
            return true
        }

        override fun onCreateWindow(
            view: WebView,
            isDialog: Boolean,
            isUserGesture: Boolean,
            resultMsg: android.os.Message,
        ): Boolean {
            anotar("janela gesto=$isUserGesture")
            aoPedirJanela(resultMsg)
            return false
        }
    }

    companion object {
        private const val INTERVALO_MS = 20L

        fun resposta(
            corpo: InputStream?,
            tipo: String = "text/html",
            status: Int = 200,
            cabecalhos: Map<String, String> = emptyMap(),
        ) = WebResourceResponse(tipo, "utf-8", status, "Motivo", cabecalhos, corpo)
    }
}
