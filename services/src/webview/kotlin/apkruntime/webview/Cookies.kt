// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.os.Handler
import android.os.Looper
import android.webkit.ValueCallback
import android.webkit.WebView
import apkruntime.webview.gerado.CookieManagerNaoAtendido

/** Os cookies de todas as páginas, que o motor guarda na pasta de dados do app. */
internal object Cookies : CookieManagerNaoAtendido() {
    /** Antes do primeiro WebView não há motor nem cookie nenhum. */
    @Volatile var comMotor = false

    /** As páginas em que o app aceita cookies de outro site. */
    private val deTerceiros = mutableSetOf<Int>()

    override fun getCookie(url: String): String? = if (comMotor) Motor.lerCookies(enderecoCanonico(url)).get().ifEmpty { null } else null

    /** Espera os cookies chegarem ao disco, como no Android. */
    override fun flush() {
        if (comMotor) Motor.esvaziarCookies().get()
    }

    /** O retorno vem na thread de quem chama, se ela tem Looper, como no Android. */
    override fun removeAllCookies(callback: ValueCallback<Boolean>?) {
        val thread = Looper.myLooper()?.let(::Handler)
        check(callback == null || thread != null) { "ValueCallback pede uma thread com Looper" }
        val retornar = { algum: Boolean ->
            if (callback != null) thread?.post { callback.onReceiveValue(algum) }
            Unit
        }
        if (comMotor) Motor.apagarCookies().thenAccept { retornar(it > 0) } else retornar(false)
    }

    /**
     * O Chromium decide isto para o processo inteiro, e não por página: basta um WebView aceitar para os
     * outros aceitarem também.
     */
    @Synchronized
    override fun setAcceptThirdPartyCookies(
        webview: WebView,
        accept: Boolean,
    ) = mudar(pagina(webview), accept)

    @Synchronized
    override fun acceptThirdPartyCookies(webview: WebView) = pagina(webview) in deTerceiros

    @Synchronized
    fun esquecer(pagina: Int) = mudar(pagina, false)

    private fun mudar(
        pagina: Int,
        aceita: Boolean,
    ) {
        val antes = deTerceiros.isNotEmpty()
        if (aceita) deTerceiros += pagina else deTerceiros -= pagina
        if (deTerceiros.isNotEmpty() != antes) Motor.nativeAceitarCookiesDeTerceiros(!antes)
    }

    private fun pagina(webview: WebView) = (webview.webViewProvider as ProvedorDaPagina).pagina
}
