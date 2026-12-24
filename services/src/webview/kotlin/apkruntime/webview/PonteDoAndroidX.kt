// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.net.Uri
import android.webkit.WebView
import apkruntime.servicos.NaoAtendido
import java.lang.reflect.InvocationHandler
import java.lang.reflect.Method

/**
 * A conversa com o androidx.webkit do app. Os dois lados têm carregadores diferentes, e só
 * InvocationHandler e tipos do framework passam de um ao outro: o app chama o provider pelo nome do
 * método das interfaces de org.chromium.support_lib_boundary dele, e o provider chama o app por essas
 * mesmas interfaces, achadas no carregador do app. O Runtime não leva cópia delas.
 */
internal object PonteDoAndroidX {
    private const val FRONTEIRA = "org.chromium.support_lib_boundary"

    /** Os recursos que o provider atende. O AndroidX recusa ao app os que não estão aqui. */
    private val RECURSOS = arrayOf("WEB_MESSAGE_LISTENER", "DOCUMENT_START_SCRIPT:1")

    fun atender(
        api: String,
        tratar: (metodo: String, argumentos: Array<Any?>) -> Any?,
    ) = InvocationHandler { _, metodo, argumentos ->
        when (metodo.name) {
            "toString" -> api
            "hashCode" -> System.identityHashCode(tratar)
            else -> tratar(metodo.name, argumentos ?: emptyArray()).takeIf { it != Unit }
        }
    }

    val fabrica: InvocationHandler =
        atender("androidx.webkit.WebViewCompat") { metodo, argumentos ->
            when (metodo) {
                "getSupportedFeatures" -> RECURSOS
                "createWebView" -> doWebView((argumentos[0] as WebView).webViewProvider as ProvedorDaPagina)
                else -> throw NaoAtendido.falha("androidx.webkit", metodo)
            }
        }

    private fun doWebView(provedor: ProvedorDaPagina) =
        atender("androidx.webkit.WebViewCompat") { metodo, argumentos ->
            when (metodo) {
                "addWebMessageListener" -> {
                    provedor.regras.porObjeto(argumentos[0] as String, origens(argumentos[1]), argumentos[2] as InvocationHandler)
                }

                "removeWebMessageListener" -> {
                    provedor.regras.tirarObjeto(argumentos[0] as String)
                }

                "addDocumentStartJavaScript" -> {
                    tirador(provedor.regras.porScript(argumentos[0] as String, origens(argumentos[1])))
                }

                else -> {
                    throw NaoAtendido.falha("androidx.webkit.WebViewCompat", metodo)
                }
            }
        }

    private fun origens(argumento: Any?) = (argumento as Array<*>).map { it as String }.toTypedArray()

    private fun tirador(tirar: () -> Unit) =
        atender("androidx.webkit.ScriptHandler") { metodo, _ ->
            if (metodo != "remove") throw NaoAtendido.falha("androidx.webkit.ScriptHandler", metodo)
            tirar()
        }

    /** Chama WebMessageListener.onPostMessage do app. */
    fun entregar(
        ouvinte: InvocationHandler,
        vista: WebView,
        texto: String,
        origem: Uri,
        principal: Boolean,
        resposta: InvocationHandler,
    ) {
        val mensagem =
            atender("androidx.webkit.WebMessageCompat") { metodo, _ ->
                when (metodo) {
                    "getData" -> texto
                    "getPorts" -> emptyArray<InvocationHandler>()
                    "getSupportedFeatures" -> emptyArray<String>()
                    else -> throw NaoAtendido.falha("androidx.webkit.WebMessageCompat", metodo)
                }
            }
        val metodo = metodoDoApp(ouvinte, "WebMessageListenerBoundaryInterface", "onPostMessage")
        ouvinte.invoke(null, metodo, arrayOf(vista, mensagem, origem, principal, resposta))
    }

    private fun metodoDoApp(
        ouvinte: InvocationHandler,
        classe: String,
        nome: String,
    ): Method = Class.forName("$FRONTEIRA.$classe", true, ouvinte.javaClass.classLoader).methods.single { it.name == nome }
}
