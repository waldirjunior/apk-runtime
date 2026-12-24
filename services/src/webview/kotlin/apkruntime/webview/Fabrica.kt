// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.content.Context
import android.os.Build
import android.webkit.CookieManager
import android.webkit.WebView
import android.webkit.WebViewFactoryProvider
import android.webkit.WebViewProvider
import apkruntime.servicos.NaoAtendido
import apkruntime.servicos.WebViewDoRuntime
import apkruntime.webview.gerado.StaticsNaoAtendido
import apkruntime.webview.gerado.WebViewFactoryProviderNaoAtendido

/**
 * O provider de android.webkit do Runtime: o que o framework pede para criar um WebView e para as
 * funções estáticas dele. O que a tabela da D4.1 (docs/pesquisa/webview-cef.md) não lista falha com o nome.
 */
class Fabrica : WebViewFactoryProviderNaoAtendido() {
    private var iniciado = false

    override fun createWebView(
        webView: WebView,
        privateAccess: WebView.PrivateAccess,
    ): WebViewProvider {
        iniciarMotor(webView.context)
        return ProvedorDaPagina(webView, privateAccess)
    }

    @Synchronized
    private fun iniciarMotor(contexto: Context) {
        if (iniciado) return
        val pasta = contexto.applicationContext.getDir("webview", Context.MODE_PRIVATE)
        Motor.iniciar(pasta.path, AGENTE, idiomas(contexto))
        iniciado = true
        Cookies.comMotor = true
    }

    private fun idiomas(contexto: Context): String {
        val doApp = contexto.resources.configuration.locales
        return (0 until doApp.size())
            .map { doApp[it].toLanguageTag() }
            .plus("en-US")
            .distinct()
            .joinToString(",")
    }

    private val estaticas =
        object : StaticsNaoAtendido() {
            override fun getDefaultUserAgent(context: Context?): String = AGENTE

            override fun setWebContentsDebuggingEnabled(enable: Boolean) {
                if (enable) throw NaoAtendido.falha(WEBVIEW, "setWebContentsDebuggingEnabled(true)")
            }
        }

    override fun getStatics(): WebViewFactoryProvider.Statics = estaticas

    override fun getCookieManager(): CookieManager = Cookies

    override fun getWebViewClassLoader(): ClassLoader = checkNotNull(javaClass.classLoader)

    companion object {
        const val WEBVIEW = "android.webkit.WebView"

        /** O User-Agent no formato do WebView do Android, com a versão do Chromium só pelo número maior. */
        val AGENTE =
            "Mozilla/5.0 (Linux; Android ${Build.VERSION.RELEASE}; ${Build.MODEL} Build/${Build.ID}; wv) " +
                "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 " +
                "Chrome/${WebViewDoRuntime.VERSAO.substringBefore('.')}.0.0.0 Mobile Safari/537.36"
    }
}
