// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.webkit.ConsoleMessage
import android.webkit.DownloadListener
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.webkit.WebViewProvider
import apkruntime.servicos.NaoAtendido
import apkruntime.webview.gerado.WebViewProviderNaoAtendido
import java.io.FileNotFoundException
import java.net.URLConnection
import java.util.concurrent.Executor
import java.util.concurrent.SynchronousQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

/**
 * O que está por trás de um WebView: repassa os pedidos do app ao motor e conta ao app, na thread de
 * interface, o que acontece na página. As requisições da página são a exceção: o app responde a elas em
 * threads de fundo, como no Android.
 *
 * O WebView chama isto já no construtor da View, antes de estar pronto; nada aqui o usa na criação.
 */
internal class ProvedorDaPagina(
    private val vista: WebView,
    acesso: WebView.PrivateAccess,
) : WebViewProviderNaoAtendido(),
    Motor.Ouvinte {
    private val interfaceDoApp = Handler(checkNotNull(Looper.myLooper()))
    val pagina = Motor.novaPagina(this)
    private val ajustes = Ajustes(::ajustar) { Motor.nativeDefinirAgente(pagina, it) }.also(::ajustar)
    private val desenho = VistaDaPagina(vista, acesso, pagina)
    private var destruido = false

    /** Os objetos de mensagem e os scripts de início, que o AndroidX configura. */
    val regras = RegrasDaPagina(vista, pagina)

    @Volatile private var cliente = WebViewClient()
    private var navegador: WebChromeClient? = null
    private var downloads: DownloadListener? = null

    private val prontos = DocumentosProntos()

    @Volatile private var carga: Carga? = null

    private var endereco: String? = null

    /** O endereço da página para o motor, e o da última carga pedida, que pode ainda não ter entrado. */
    private var noMotor = DadosEmMemoria.EM_BRANCO
    private var pedido = DadosEmMemoria.EM_BRANCO
    private var titulo: String? = null
    private var progresso = COMPLETO
    private var volta = false
    private var avanca = false

    private val resultados = mutableMapOf<Int, ValueCallback<String>>()
    private var proximoResultado = 0

    private fun ajustar(novos: Ajustes) = Motor.nativeAjustar(pagina, novos.javascript, novos.armazenamento)

    /** Depois de destroy o WebView não faz mais nada, e o Android só avisa no log. */
    private inline fun seVivo(operacao: () -> Unit) {
        if (destruido) Log.w(ETIQUETA, "WebView usado depois de destroy", Throwable()) else operacao()
    }

    // ---------------------------------------------------------------- pedidos do app

    override fun init(
        javaScriptInterfaces: Map<String, Any>?,
        privateBrowsing: Boolean,
    ) {
        if (!javaScriptInterfaces.isNullOrEmpty()) throw NaoAtendido.falha(Fabrica.WEBVIEW, "addJavascriptInterface")
        if (privateBrowsing) throw NaoAtendido.falha(Fabrica.WEBVIEW, "WebView(privateBrowsing = true)")
        vista.isFocusable = true
        vista.isFocusableInTouchMode = true
        vista.setWillNotDraw(false)
        desenho.dimensionar()
        desenho.seguirTema()
    }

    override fun destroy() {
        if (destruido) return
        destruido = true
        desenho.soltar()
        resultados.clear()
        Cookies.esquecer(pagina)
        Motor.nativeFechar(pagina)
    }

    override fun loadUrl(url: String) = loadUrl(url, null)

    override fun loadUrl(
        url: String,
        additionalHttpHeaders: Map<String, String>?,
    ) = seVivo {
        if (url.startsWith(JAVASCRIPT, ignoreCase = true)) {
            avaliar(Uri.decode(url.substring(JAVASCRIPT.length)), null)
        } else {
            carregar(url, additionalHttpHeaders?.ifEmpty { null }?.let { Carga(url, "GET", it) })
        }
    }

    override fun postUrl(
        url: String,
        postData: ByteArray?,
    ) = seVivo { carregar(url, Carga(url, "POST", mapOf("Content-Type" to "application/x-www-form-urlencoded"))) }

    private fun carregar(
        url: String,
        propria: Carga?,
    ) {
        prontos.esquecer(url)
        carga = propria
        navegar(url, url)
    }

    override fun loadDataWithBaseURL(
        baseUrl: String?,
        data: String,
        mimeType: String?,
        encoding: String?,
        historyUrl: String?,
    ) = seVivo {
        val novos = DadosEmMemoria.criar(baseUrl, data, mimeType, historyUrl)
        prontos.guardar(novos)
        carga = null
        navegar(novos.endereco, novos.noHistorico)
    }

    private fun navegar(
        destino: String,
        visto: String,
    ) {
        ajustes.fixados = true
        endereco = visto
        pedido = destino
        Motor.nativeCarregar(pagina, destino)
    }

    override fun evaluateJavaScript(
        script: String,
        resultCallback: ValueCallback<String>?,
    ) = seVivo { avaliar(script, resultCallback) }

    private fun avaliar(
        script: String,
        retorno: ValueCallback<String>?,
    ) {
        ajustes.fixados = true
        val id = proximoResultado++
        if (retorno != null) resultados[id] = retorno
        Motor.nativeAvaliar(pagina, id, script)
    }

    private fun comandar(comando: Motor.Comando) = seVivo { Motor.comandar(pagina, comando) }

    override fun goBack() = comandar(Motor.Comando.VOLTAR)

    override fun goForward() = comandar(Motor.Comando.AVANCAR)

    override fun reload() = comandar(Motor.Comando.RECARREGAR)

    override fun stopLoading() = comandar(Motor.Comando.PARAR)

    override fun clearHistory() {
        prontos.manter(listOf(noMotor, pedido))
        comandar(Motor.Comando.LIMPAR_HISTORICO)
    }

    /** O cache é o da memória: as respostas do app não vão ao disco. */
    override fun clearCache(includeDiskFiles: Boolean) = comandar(Motor.Comando.LIMPAR_CACHE)

    /** O motor não guarda o que se digita em formulários. */
    override fun clearFormData() = Unit

    override fun onPause() = seVivo { desenho.pausar(true) }

    override fun onResume() = seVivo { desenho.pausar(false) }

    override fun canGoBack() = volta

    override fun canGoForward() = avanca

    override fun getUrl() = endereco

    override fun getTitle() = titulo

    override fun getProgress() = progresso

    override fun getSettings(): WebSettings = ajustes

    override fun setWebViewClient(client: WebViewClient?) {
        cliente = client ?: WebViewClient()
    }

    override fun getWebViewClient() = cliente

    /** Nenhum objeto entra por addJavascriptInterface, e não há o que tirar. */
    override fun removeJavascriptInterface(interfaceName: String) = Unit

    override fun setWebChromeClient(client: WebChromeClient?) {
        navegador = client
    }

    override fun getWebChromeClient() = navegador

    override fun setDownloadListener(listener: DownloadListener?) {
        downloads = listener
    }

    override fun getViewDelegate(): WebViewProvider.ViewDelegate = desenho

    override fun getScrollDelegate(): WebViewProvider.ScrollDelegate = desenho.rolagem

    // ---------------------------------------------------------------- o que acontece na página

    override fun aconteceu(evento: Motor.Evento) {
        if (evento.tipo == Motor.REQUISICAO) {
            FUNDO.execute { atender(evento) }
        } else {
            interfaceDoApp.post { if (!destruido) contar(evento) }
        }
    }

    private fun contar(evento: Motor.Evento) {
        val textos = evento.textos
        when (evento.tipo) {
            Motor.INICIO -> {
                cliente.onPageStarted(vista, contado(textos[0]), null as Bitmap?)
            }

            Motor.FIM -> {
                cliente.onPageFinished(vista, contado(textos[0]))
            }

            Motor.ENDERECO -> {
                mudouEndereco(textos[0], evento.marca)
            }

            Motor.CARREGANDO -> {
                volta = evento.numero and 1 != 0L
                avanca = evento.numero and 2 != 0L
            }

            Motor.PROGRESSO -> {
                progresso = evento.numero.toInt()
                navegador?.onProgressChanged(vista, progresso)
            }

            Motor.TITULO -> {
                titulo = textos[0]
                navegador?.onReceivedTitle(vista, textos[0])
            }

            Motor.ERRO -> {
                cliente.onReceivedError(vista, PedidoDoWebView(erroDe(evento)), ErroDoWebView(evento.numero.toInt(), textos[1]))
            }

            Motor.NAVEGACAO -> {
                decidir(evento)
            }

            Motor.MENSAGEM -> {
                regras.recebeu(textos, evento.marca)
            }

            Motor.RESULTADO -> {
                resultados.remove(evento.id.toInt())?.onReceiveValue(textos[0])
            }

            Motor.CONSOLE -> {
                anotar(evento)
            }

            Motor.JANELA -> {
                pedirJanela(textos[0], evento.marca)
            }

            Motor.DOWNLOAD -> {
                downloads?.onDownloadStart(textos[0], ajustes.userAgentString, textos[1], textos[2], evento.numero)
            }

            Motor.PROCESSO_ACABOU -> {
                acabou(evento.marca)
            }

            Motor.EDITOR -> {
                desenho.mudouEditor(evento.marca)
            }

            Motor.ROLAGEM -> {
                desenho.rolou(evento.numero.toInt(), evento.id.toInt(), textos[0].toInt(), textos[1].toInt())
            }
        }
    }

    /** O endereço que o app conhece: o do documento dado pronto sem base não é o que o motor carrega. */
    private fun contado(doMotor: String) = prontos.em(doMotor)?.contado ?: doMotor

    private fun mudouEndereco(
        doMotor: String,
        recarga: Boolean,
    ) {
        noMotor = doMotor
        endereco = prontos.em(doMotor)?.noHistorico ?: doMotor
        cliente.doUpdateVisitedHistory(vista, contado(doMotor), recarga)
    }

    private fun erroDe(evento: Motor.Evento) = Pedido(contado(evento.textos[0]), "GET", emptyMap(), principal = evento.marca, gesto = false)

    private fun decidir(evento: Motor.Evento) {
        val pedido = Pedido.ler(evento.textos, principal = evento.marca, gesto = evento.numero != 0L)
        val doApp = cliente.shouldOverrideUrlLoading(vista, PedidoDoWebView(pedido))
        if (evento.id != 0L) {
            Motor.nativeDecidirNavegacao(evento.id, doApp)
        } else if (!doApp) {
            avisarEsquema(pedido.endereco)
        }
    }

    private fun avisarEsquema(destino: String) = Log.w(ETIQUETA, "a página não navega a $destino: o esquema não é de página")

    private fun anotar(evento: Motor.Evento) {
        val (mensagem, fonte) = evento.textos
        val nivel =
            when (evento.numero.toInt()) {
                CEF_DEPURACAO -> ConsoleMessage.MessageLevel.DEBUG
                CEF_AVISO -> ConsoleMessage.MessageLevel.WARNING
                CEF_ERRO, CEF_FATAL -> ConsoleMessage.MessageLevel.ERROR
                else -> ConsoleMessage.MessageLevel.LOG
            }
        val linha = evento.id.toInt()
        if (navegador?.onConsoleMessage(ConsoleMessage(mensagem, fonte, linha, nivel)) != true) {
            Log.i(ETIQUETA, "[$nivel:CONSOLE($linha)] \"$mensagem\", fonte: $fonte")
        }
    }

    /**
     * A página pediu uma janela, com um gesto ou com o ajuste que o dispensa. No WebView sem suporte a
     * várias janelas, o destino é o próprio WebView. O app que as aceita é perguntado, como no Android; se
     * ele der um WebView para ela, o pedido falha com o nome, porque a janela não abre.
     */
    private fun pedirJanela(
        destino: String,
        gesto: Boolean,
    ) {
        if (!gesto && !ajustes.javaScriptCanOpenWindowsAutomatically) {
            Log.w(ETIQUETA, "a janela que a página pediu sem um gesto não abre: $destino")
            return
        }
        if (!ajustes.janelas) {
            navegarNoLugarDaJanela(destino, gesto)
            return
        }
        val resposta =
            Handler(interfaceDoApp.looper) {
                throw NaoAtendido.falha("android.webkit.WebChromeClient", "onCreateWindow com um WebView novo")
            }
        navegador?.onCreateWindow(vista, false, gesto, resposta.obtainMessage(0, vista.WebViewTransport()))
    }

    private fun navegarNoLugarDaJanela(
        destino: String,
        gesto: Boolean,
    ) {
        // A janela vazia, que a página encheria por script, e o destino que o Chromium recusou a ela.
        if (destino.isEmpty() || destino.startsWith(DadosEmMemoria.EM_BRANCO)) {
            Log.w(ETIQUETA, "a página pediu uma janela vazia, que não abre")
            return
        }
        val pedido = Pedido(destino, "GET", emptyMap(), principal = true, gesto)
        if (cliente.shouldOverrideUrlLoading(vista, PedidoDoWebView(pedido))) return
        if (DE_PAGINA.containsMatchIn(destino)) carregar(destino, null) else avisarEsquema(destino)
    }

    /** Como no Android: o app que não trata o fim do processo da página termina junto. */
    private fun acabou(caiu: Boolean) {
        val detalhe =
            object : RenderProcessGoneDetail() {
                override fun didCrash() = caiu

                override fun rendererPriorityAtExit() = WebView.RENDERER_PRIORITY_IMPORTANT
            }
        check(cliente.onRenderProcessGone(vista, detalhe)) { "o processo da página acabou, e o app não tratou onRenderProcessGone" }
    }

    // ---------------------------------------------------------------- requisições, nas threads de fundo

    private fun atender(evento: Motor.Evento) {
        val daPagina = Pedido.ler(evento.textos, principal = evento.marca, gesto = evento.numero and COM_GESTO != 0L)
        // O endereço de um documento dado pronto, quando é a página que navega a ele, é do app.
        if (evento.numero and NAVEGACAO_DA_PAGINA != 0L) prontos.esquecer(daPagina.endereco)
        val emMemoria = if (daPagina.principal) prontos.em(daPagina.endereco) else null
        if (emMemoria != null) {
            responder(evento.id, emMemoria.resposta, emMemoria.corpo())
            return
        }
        val pedido = carga?.takeIf { it.ehDe(daPagina) }?.let(daPagina::comoPedido) ?: daPagina
        val resposta = cliente.shouldInterceptRequest(vista, PedidoDoWebView(pedido))
        if (resposta == null) {
            naoInterceptar(evento.id, pedido.endereco)
            return
        }
        val corpo = resposta.data
        val convertida =
            with(resposta) {
                Resposta.converter(statusCode, reasonPhrase, mimeType, encoding, responseHeaders, temCorpo = corpo != null)
            }
        if (convertida.status >= PRIMEIRO_ERRO_HTTP) avisarErroHttp(pedido, resposta)
        responder(evento.id, convertida, corpo)
    }

    /** O que o app não responde é um arquivo do APK dele, que no Android o WebView sempre lê, ou falha. */
    private fun naoInterceptar(
        requisicao: Long,
        endereco: String,
    ) {
        val uri = Uri.parse(endereco)
        val caminho = uri.path.orEmpty()
        if (uri.scheme != "file") {
            Motor.nativeNaoInterceptar(requisicao, ERR_INTERNET_DISCONNECTED)
        } else if (!caminho.startsWith(ARQUIVOS_DO_APK)) {
            Motor.nativeNaoInterceptar(requisicao, ERR_ACCESS_DENIED)
        } else {
            val arquivo =
                try {
                    vista.context.assets.open(caminho.removePrefix(ARQUIVOS_DO_APK))
                } catch (_: FileNotFoundException) {
                    Motor.nativeNaoInterceptar(requisicao, ERR_FILE_NOT_FOUND)
                    return
                }
            val tipo = URLConnection.guessContentTypeFromName(caminho)
            responder(requisicao, Resposta.converter(OK, null, tipo, null, null, temCorpo = true), arquivo)
        }
    }

    private fun avisarErroHttp(
        pedido: Pedido,
        resposta: WebResourceResponse,
    ) = interfaceDoApp.post { if (!destruido) cliente.onReceivedHttpError(vista, PedidoDoWebView(pedido), resposta) }

    private fun responder(
        requisicao: Long,
        resposta: Resposta,
        corpo: java.io.InputStream?,
    ) {
        with(resposta) { Motor.nativeResponder(requisicao, status, motivo, tipo, codificacao, cabecalhos) }
        val erro = entregarCorpo(corpo) { parte, tamanho -> Motor.nativeEntregarCorpo(requisicao, parte, tamanho) }
        if (erro != null) Log.w(ETIQUETA, "o corpo da resposta do app não foi lido até o fim", erro)
        Motor.nativeFimDoCorpo(requisicao, erro != null)
    }

    private class PedidoDoWebView(
        private val pedido: Pedido,
    ) : WebResourceRequest {
        override fun getUrl(): Uri = Uri.parse(pedido.endereco)

        override fun isForMainFrame() = pedido.principal

        override fun isRedirect() = false

        override fun hasGesture() = pedido.gesto

        override fun getMethod() = pedido.metodo

        override fun getRequestHeaders() = pedido.cabecalhos
    }

    private class ErroDoWebView(
        private val doChromium: Int,
        private val descricao: String,
    ) : WebResourceError() {
        override fun getErrorCode() = codigoDoErro(doChromium)

        override fun getDescription(): CharSequence = descricao.ifEmpty { "net::ERR $doChromium" }
    }

    private companion object {
        const val ETIQUETA = "WebView"
        const val JAVASCRIPT = "javascript:"
        const val COMPLETO = 100
        const val OK = 200
        const val PRIMEIRO_ERRO_HTTP = 400
        const val ARQUIVOS_DO_APK = "/android_asset/"

        /** O que uma página abre por cima dela mesma. */
        val DE_PAGINA = Regex("^(https?|file|blob):", RegexOption.IGNORE_CASE)

        // O número de uma requisição (glue/cef/motor.h).
        const val COM_GESTO = 1L
        const val NAVEGACAO_DA_PAGINA = 2L

        // cef_log_severity_t.
        const val CEF_DEPURACAO = 1
        const val CEF_AVISO = 3
        const val CEF_ERRO = 4
        const val CEF_FATAL = 5

        const val OCIOSA_S = 10L

        /**
         * As threads em que os apps respondem às requisições, sem limite: um app pode segurar qualquer número
         * de respostas abertas, também de uma página que já saiu, e o documento seguinte só entra com uma
         * thread livre. Nenhuma fica viva sem trabalho.
         */
        val FUNDO: Executor =
            ThreadPoolExecutor(0, Int.MAX_VALUE, OCIOSA_S, TimeUnit.SECONDS, SynchronousQueue()) {
                Thread(it, "WebView-requisicao").apply { isDaemon = true }
            }
    }
}
