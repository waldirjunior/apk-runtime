// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hellowebview

import android.content.res.AssetManager
import android.graphics.Bitmap
import android.util.Log
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import java.io.FileNotFoundException

/** Serve a página dos assets do app, e nada além dela: qualquer outro endereço recebe 404. */
class PaginaDoApp(
    private val arquivos: AssetManager,
) : WebViewClient() {
    override fun shouldInterceptRequest(
        view: WebView,
        request: WebResourceRequest,
    ): WebResourceResponse {
        val nome =
            request.url.path
                .orEmpty()
                .removePrefix("/")
                .ifEmpty { "index.html" }
        val tipo = TIPOS[nome.substringAfterLast('.')].takeIf { "${request.url.scheme}://${request.url.host}" == ORIGEM }
        val corpo =
            try {
                tipo?.let { arquivos.open(nome) }
            } catch (_: FileNotFoundException) {
                null
            }
        val pedido = "${request.method} ${request.url}, documento: ${request.isForMainFrame}"
        Log.i(MainActivity.TAG, "requisição: $pedido, servida: ${corpo != null}")
        return if (corpo == null) {
            WebResourceResponse("text/plain", "utf-8", 404, "Not Found", emptyMap(), null)
        } else {
            WebResourceResponse(tipo, "utf-8", 200, "OK", mapOf("Cache-Control" to "no-store"), corpo)
        }
    }

    override fun onPageStarted(
        view: WebView,
        url: String,
        favicon: Bitmap?,
    ) {
        Log.i(MainActivity.TAG, "página começou: $url")
    }

    override fun onPageFinished(
        view: WebView,
        url: String,
    ) {
        Log.i(MainActivity.TAG, "página terminou: $url, título: ${view.title}")
    }

    override fun onReceivedError(
        view: WebView,
        request: WebResourceRequest,
        error: WebResourceError,
    ) {
        Log.e(MainActivity.TAG, "erro ${error.errorCode} em ${request.url}: ${error.description}")
    }

    companion object {
        /** O domínio .invalid não existe em rede nenhuma (RFC 2606). */
        const val ORIGEM = "https://hello-webview.invalid"
        private val TIPOS =
            mapOf("html" to "text/html", "css" to "text/css", "js" to "text/javascript", "svg" to "image/svg+xml")
    }
}
