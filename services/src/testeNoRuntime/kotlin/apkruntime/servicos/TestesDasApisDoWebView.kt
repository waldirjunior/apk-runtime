// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.webkit.CookieManager
import android.webkit.WebSettings
import android.webkit.WebView
import apkruntime.servicos.PaginaDeTeste.Companion.resposta
import java.io.ByteArrayInputStream
import java.io.File
import java.io.InputStream
import java.util.concurrent.CompletableFuture
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Teste das APIs de android.webkit da tabela da D4.1 (docs/pesquisa/webview-cef.md), dentro do Runtime, com
 * a janela nativa de teste e um WebView criado pelo teste no processo do hello-webview: uma linha por grupo
 * de APIs. As de androidx.webkit são do app (TestesDoWebView). Para o fim do processo da página, o roteiro
 * pede a quem o rodou que o encerre.
 *
 * Argumento: o APK da Instalação.
 */
object TestesDasApisDoWebView {
    private const val A = "https://a.invalid"
    private const val B = "https://b.invalid"
    private const val GRANDE = 3 * 1024 * 1024

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            Hospedeiro.sintetizarFoco(true)
            val pagina = PaginaDeTeste(this)
            conferirDadosEmMemoria(pagina)
            conferirCargas(pagina)
            conferirErros(pagina)
            conferirHistorico(pagina)
            conferirNavegacao(pagina)
            conferirRetornosDoNavegador(pagina)
            conferirAgente(pagina)
            conferirPausa(pagina)
            conferirCookies(pagina)
            conferirAjustes(this)
            conferirRecusas(pagina)
            // As páginas dividem o processo, e o app que não trata o fim dele termina junto, como no Android.
            naPrincipal { (layout.getChildAt(0) as WebView).destroy() }
            conferirFimDoProcesso(pagina)
            pagina.fechar()
            println("ok destroy")
        }
    }

    private fun igual(
        obtido: Any?,
        esperado: Any?,
        oQue: String,
    ) = check(obtido == esperado) { "$oQue: $obtido, esperava $esperado" }

    private fun conferirDadosEmMemoria(pagina: PaginaDeTeste) {
        pagina.servir("$A/script.js", "document.title = 'com base ' + location.origin", "text/javascript")
        pagina.naPrincipal {
            loadDataWithBaseURL("$A/", "<title>x</title><script src=script.js></script>", "text/html", "utf-8", null)
        }
        pagina.esperar("começou $A/")
        pagina.esperar("terminou $A/")
        pagina.esperarNaPagina("document.title", "\"com base $A\"")
        igual(pagina.naPrincipal { url }, "about:blank", "getUrl sem histórico")
        println("ok loadDataWithBaseURL com base: a página é da origem dela, e os recursos passam pelo app")

        val texto = "ç".repeat(GRANDE)
        pagina.naPrincipal { loadDataWithBaseURL(null, "<title>sem base</title><p>$texto", null, null, null) }
        pagina.esperar("terminou about:blank")
        igual(pagina.avaliar("[origin, document.querySelector('p').textContent.length].join()"), "\"null,$GRANDE\"", "sem base")
        igual(pagina.naPrincipal { title }, "sem base", "getTitle")
        println("ok loadDataWithBaseURL sem base: origem opaca, com ${GRANDE / 1024 / 1024} milhões de letras")
    }

    private fun conferirCargas(pagina: PaginaDeTeste) {
        pagina.servir("$A/", "<title>a</title>")
        pagina.naPrincipal { loadUrl("$A/", mapOf("X-Do-App" to "sim")) }
        pagina.esperar("terminou $A/")
        with(pagina.ultimoDocumento()) {
            igual(
                listOf(url.toString(), method, isForMainFrame, isRedirect, requestHeaders["X-Do-App"]),
                listOf("$A/", "GET", true, false, "sim"),
                "loadUrl",
            )
        }
        igual(pagina.naPrincipal { listOf(url, title, progress) }, listOf("$A/", "a", 100), "getUrl, getTitle e getProgress")
        pagina.naPrincipal { postUrl("$A/", "x=1".toByteArray()) }
        pagina.esperar("terminou $A/")
        igual(pagina.ultimoDocumento().method, "POST", "postUrl")
        println("ok loadUrl com cabeçalhos, postUrl, getUrl, getTitle e getProgress")

        val lido = CountDownLatch(1)
        pagina.respostas["$A/lenta"] = {
            resposta(
                object : InputStream() {
                    override fun read(): Int {
                        lido.countDown()
                        Thread.sleep(Long.MAX_VALUE)
                        return -1
                    }
                },
            )
        }
        pagina.naPrincipal { loadUrl("$A/lenta") }
        check(lido.await(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)) { "a resposta lenta não foi lida" }
        pagina.naPrincipal { stopLoading() }
        pagina.carregar("$A/")
        println("ok stopLoading com a resposta no meio, e a carga seguinte")
    }

    private fun conferirErros(pagina: PaginaDeTeste) {
        pagina.respostas["$A/404"] = { resposta(ByteArrayInputStream("<title>não achei</title>".toByteArray()), status = 404) }
        pagina.naPrincipal { loadUrl("$A/404") }
        pagina.esperar("http 404 $A/404")
        pagina.esperar("terminou $A/404")
        igual(pagina.naPrincipal { title }, "não achei", "o corpo da resposta de erro")
        pagina.respostas["$A/sem-corpo"] = { resposta(null, status = 204) }
        igual(pagina.avaliar("0"), "0", "a página viva")
        println("ok onReceivedHttpError, com o corpo do app na página")

        pagina.naPrincipal { loadUrl("$A/nao-interceptada") }
        val erro = pagina.esperar("erro -2 $A/nao-interceptada principal=true")
        println("ok onReceivedError sem resposta do app: ${erro.substringAfterLast(' ')}")
        pagina.carregar("$A/")
        pagina.avaliar("fetch('/recurso').catch(() => 0); 0")
        pagina.esperar("erro -2 $A/recurso principal=false")
        println("ok onReceivedError de um recurso")
    }

    private fun conferirHistorico(pagina: PaginaDeTeste) {
        pagina.servir("$B/", "<title>b</title>")
        pagina.naPrincipal { clearHistory() }
        pagina.carregar("$A/")
        pagina.naPrincipal { loadUrl("$B/") }
        pagina.esperar("histórico $B/ recarga=false")
        pagina.esperar("terminou $B/")
        igual(pagina.naPrincipal { canGoBack() to canGoForward() }, true to false, "canGoBack e canGoForward")
        pagina.naPrincipal { goBack() }
        pagina.esperar("terminou $A/")
        igual(pagina.naPrincipal { canGoForward() }, true, "canGoForward depois de voltar")
        pagina.naPrincipal { goForward() }
        pagina.esperar("terminou $B/")
        pagina.naPrincipal { reload() }
        pagina.esperar("histórico $B/ recarga=true")
        pagina.esperar("terminou $B/")
        println("ok goBack, goForward, reload, canGoBack, canGoForward e doUpdateVisitedHistory")
        pagina.naPrincipal {
            clearHistory()
            clearCache(true)
            clearFormData()
        }
        pagina.esperarAte("o histórico limpo") { !canGoBack() && !canGoForward() }
        igual(pagina.naPrincipal { url }, "$B/", "a página depois de clearHistory")
        println("ok clearHistory, clearCache e clearFormData")
    }

    private fun PaginaDeTeste.esperarAte(
        oQue: String,
        condicao: WebView.() -> Boolean,
    ) {
        repeat((AppEmTeste.PRAZO_MS / 20).toInt()) {
            if (naPrincipal(condicao)) return
            Thread.sleep(20)
        }
        error("não aconteceu: $oQue")
    }

    private fun conferirNavegacao(pagina: PaginaDeTeste) {
        pagina.servir("$A/ligacao", "<body style='margin:0'><a href='$B/' style='display:block;height:100vh'>b</a>")
        pagina.carregar("$A/ligacao")
        pagina.retornosPendentes()
        pagina.cancelar = { true }
        pagina.clicar()
        pagina.esperar("navegar $B/ gesto=true principal=true")
        pagina.avaliar("location.href = 'intent://x#Intent;end'; 0")
        pagina.esperar("navegar intent://x#Intent;end")
        igual(pagina.avaliar("location.href"), "\"$A/ligacao\"", "a página depois da navegação recusada")
        pagina.cancelar = { false }
        pagina.avaliar("location.href = '$B/'; 0")
        pagina.esperar("navegar $B/ gesto=false principal=true")
        pagina.esperar("terminou $B/")
        println("ok shouldOverrideUrlLoading: recusada, de outro esquema e aceita")
    }

    private fun conferirRetornosDoNavegador(pagina: PaginaDeTeste) {
        pagina.servir("$A/console", "<script>\nconsole.warn('olá', 1)</script>")
        pagina.naPrincipal { loadUrl("$A/console") }
        pagina.esperar("console WARNING olá 1 $A/console:2")
        pagina.esperar("progresso 100")
        println("ok onConsoleMessage e onProgressChanged")

        pagina
            .servir(
                "$A/janela",
                "<body style='margin:0' onclick=\"window.aberta = String(window.open('$B/'))\"><p style='height:100vh'>texto",
            )
        pagina.carregar("$A/janela")
        pagina.cancelar = { true }
        pagina.clicar()
        pagina.esperar("navegar $B/ gesto=true principal=true")
        pagina.cancelar = { false }
        pagina.esperarNaPagina("window.aberta", "\"null\"")
        check(pagina.retornosPendentes().none { it.startsWith("janela") }) { "onCreateWindow sem setSupportMultipleWindows" }
        pagina.naPrincipal { settings.setSupportMultipleWindows(true) }
        pagina.clicar()
        pagina.esperar("janela gesto=true")
        println("ok onCreateWindow só com setSupportMultipleWindows, e a janela não abre")

        pagina.respostas["$A/arquivo.zip"] = {
            resposta(ByteArrayInputStream(ByteArray(10)), "application/zip", cabecalhos = mapOf("Content-Disposition" to "attachment"))
        }
        val baixou = CompletableFuture<String>()
        pagina.naPrincipal {
            setDownloadListener { url, agente, disposicao, tipo, _ ->
                baixou.complete(listOf(url, agente == settings.userAgentString, disposicao, tipo).joinToString())
            }
        }
        pagina.avaliar("location.href = '$A/arquivo.zip'; 0")
        igual(baixou.get(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS), "$A/arquivo.zip, true, attachment, application/zip", "o download")
        println("ok setDownloadListener: o app fica sabendo, e nada é gravado")
    }

    private fun conferirAgente(pagina: PaginaDeTeste) {
        val padrao = WebSettings.getDefaultUserAgent(pagina.vista.context)
        check(Regex("Mozilla/5\\.0 \\(Linux; Android 16; .*; wv\\) .* Chrome/\\d+\\.0\\.0\\.0 Mobile Safari/537\\.36").matches(padrao)) {
            padrao
        }
        igual(pagina.avaliar("navigator.userAgent"), "\"$padrao\"", "o User-Agent padrão")
        pagina.naPrincipal { settings.userAgentString = "Meu Agente/1" }
        pagina.carregar("$A/")
        igual(pagina.ultimoDocumento().requestHeaders["User-Agent"], "Meu Agente/1", "o User-Agent na requisição")
        igual(pagina.avaliar("navigator.userAgent"), "\"Meu Agente/1\"", "o User-Agent na página")
        pagina.naPrincipal { settings.userAgentString = null }
        igual(pagina.naPrincipal { settings.userAgentString }, padrao, "o User-Agent de volta")
        val pacote = checkNotNull(WebView.getCurrentWebViewPackage())
        println("ok User-Agent e getCurrentWebViewPackage: ${pacote.packageName} ${pacote.versionName}")
    }

    private fun conferirPausa(pagina: PaginaDeTeste) {
        pagina.carregar("$A/")
        pagina.esperarNaPagina("document.visibilityState", "\"visible\"")
        pagina.naPrincipal { onPause() }
        pagina.esperarNaPagina("document.visibilityState", "\"hidden\"")
        pagina.naPrincipal { onResume() }
        pagina.esperarNaPagina("document.visibilityState", "\"visible\"")
        println("ok onPause e onResume: a página sabe que não aparece")
    }

    private fun conferirCookies(pagina: PaginaDeTeste) {
        val cookies = CookieManager.getInstance()
        val limpar = {
            val limpou = CompletableFuture<Boolean>()
            pagina.naPrincipal { cookies.removeAllCookies(limpou::complete) }
            limpou.get(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)
        }
        pagina
            .servir(
                "$B/quadro",
                "<script>document.cookie = 'terceiro=1; SameSite=None; Secure'; parent.postMessage(document.cookie, '*')</script>",
            )
        pagina.servir("$A/cookies", "<script>onmessage = (e) => { window.doQuadro = e.data }</script><iframe src='$B/quadro'></iframe>")
        pagina.carregar("$A/cookies")
        igual(
            pagina.avaliar("document.cookie = 'um=1'; document.cookie = 'dois=2'; document.cookie"),
            "\"um=1; dois=2\"",
            "document.cookie",
        )
        igual(cookies.getCookie("$A/"), "um=1; dois=2", "getCookie")
        igual(cookies.getCookie("$B/"), null, "getCookie de outro site")
        pagina.esperarNaPagina("window.doQuadro", "\"\"")
        cookies.flush()
        igual(limpar(), true, "removeAllCookies")
        igual(cookies.getCookie("$A/"), null, "getCookie depois de removeAllCookies")
        println("ok getCookie, flush e removeAllCookies; o cookie de terceiro é recusado")
        cookies.setAcceptThirdPartyCookies(pagina.vista, true)
        igual(cookies.acceptThirdPartyCookies(pagina.vista), true, "acceptThirdPartyCookies")
        pagina.carregar("$A/cookies")
        pagina.esperarNaPagina("window.doQuadro", "\"terceiro=1\"")
        limpar()
        println("ok setAcceptThirdPartyCookies")
    }

    private fun conferirAjustes(app: AppEmTeste) {
        val sem = PaginaDeTeste(app) {}
        sem.servir("$A/ajustes", "<title>antes</title><script>document.title = 'com script'</script>")
        sem.carregar("$A/ajustes")
        igual(sem.naPrincipal { settings.javaScriptEnabled to title }, false to "antes", "JavaScript desligado, como no Android")
        sem.fechar()

        val com =
            PaginaDeTeste(app) {
                settings.apply {
                    javaScriptEnabled = true
                    domStorageEnabled = true
                    minimumFontSize = 20
                    databaseEnabled = true
                    allowFileAccess = false
                    allowContentAccess = false
                    mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                    cacheMode = WebSettings.LOAD_NO_CACHE
                    blockNetworkLoads = true
                    javaScriptCanOpenWindowsAutomatically = false
                    mediaPlaybackRequiresUserGesture = true
                    setGeolocationEnabled(false)
                    builtInZoomControls = false
                    displayZoomControls = false
                    loadWithOverviewMode = true
                    useWideViewPort = true
                    textZoom = 100
                    saveFormData = false
                }
            }
        com.servir("$A/ajustes", "<span style='font-size:5px'>letra</span><br><span style='font-size:20px'>letra</span>")
        com.carregar("$A/ajustes")
        igual(
            com.avaliar(
                "localStorage.x = 1; const [a, b] = [...document.querySelectorAll('span')].map((s) => s.offsetWidth); " +
                    "[localStorage.x, a > 0 && a === b].join()",
            ),
            "\"1,true\"",
            "domStorageEnabled e minimumFontSize",
        )
        com.naPrincipal {
            igual(
                listOf(settings.cacheMode, settings.useWideViewPort, settings.textZoom),
                listOf(WebSettings.LOAD_NO_CACHE, true, 100),
                "os guardados",
            )
        }
        com.fechar()
        println("ok WebSettings: javaScriptEnabled, domStorageEnabled, minimumFontSize e os que só se guardam")
    }

    private fun conferirRecusas(pagina: PaginaDeTeste) {
        val recusas =
            mapOf<String, WebView.() -> Unit>(
                "setAllowFileAccess(true)" to { settings.allowFileAccess = true },
                "setTextZoom(150)" to { settings.textZoom = 150 },
                "setJavaScriptEnabled depois da primeira carga" to { settings.javaScriptEnabled = false },
                "addJavascriptInterface" to { addJavascriptInterface(Any(), "x") },
                "setWebContentsDebuggingEnabled(true)" to { WebView.setWebContentsDebuggingEnabled(true) },
                "findAllAsync" to { findAllAsync("x") },
                "createPrintDocumentAdapter" to { createPrintDocumentAdapter("x") },
            )
        for ((nome, chamar) in recusas) {
            val erro = pagina.naPrincipal { runCatching { chamar() }.exceptionOrNull() }
            check(erro is MetodoNaoAtendido && nome in erro.message.orEmpty()) { "$nome: $erro" }
        }
        pagina.naPrincipal { WebView.setWebContentsDebuggingEnabled(false) }
        println("ok fora da tabela, erro com o nome: ${recusas.keys.joinToString()}")
    }

    private fun conferirFimDoProcesso(pagina: PaginaDeTeste) {
        println("encerrar o processo da página")
        pagina.esperar("processo acabou,")
        println("ok onRenderProcessGone")
    }
}
