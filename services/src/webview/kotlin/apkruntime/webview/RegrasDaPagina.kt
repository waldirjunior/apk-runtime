// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.net.Uri
import android.webkit.WebView
import apkruntime.servicos.NaoAtendido
import java.lang.reflect.InvocationHandler

/**
 * Os objetos de mensagem (addWebMessageListener) e os scripts de início de documento
 * (addDocumentStartJavaScript) de um WebView. Valem a partir do próximo documento, como no Android.
 */
internal class RegrasDaPagina(
    private val vista: WebView,
    private val pagina: Int,
) {
    private class Objeto(
        val origens: Array<String>,
        val ouvinte: InvocationHandler,
    ) {
        var ultimo: Remetente? = null
    }

    private class Script(
        val texto: String,
        val origens: Array<String>,
    )

    private val objetos = LinkedHashMap<String, Objeto>()
    private val scripts = mutableListOf<Script>()

    private fun configurar() =
        Motor.nativeConfigurarRegras(
            pagina,
            objetos.keys.toTypedArray(),
            objetos.values.map(Objeto::origens).toTypedArray(),
            scripts.map(Script::texto).toTypedArray(),
            scripts.map(Script::origens).toTypedArray(),
        )

    private fun conferirOrigens(origens: Array<String>) =
        origens.forEach { require(Motor.nativeRegraValida(it)) { "allowedOriginRules $it is invalid" } }

    fun porObjeto(
        nome: String,
        origens: Array<String>,
        ouvinte: InvocationHandler,
    ) {
        require(nome.isNotEmpty()) { "jsObjectName shouldn't be null or empty string" }
        require(nome !in objetos) { "jsObjectName $nome is already added" }
        conferirOrigens(origens)
        objetos[nome] = Objeto(origens, ouvinte)
        configurar()
    }

    fun tirarObjeto(nome: String) {
        if (objetos.remove(nome) != null) configurar()
    }

    /** Devolve quem tira o script. */
    fun porScript(
        texto: String,
        origens: Array<String>,
    ): () -> Unit {
        conferirOrigens(origens)
        val script = Script(texto, origens)
        scripts += script
        configurar()
        return { if (scripts.remove(script)) configurar() }
    }

    /** Uma mensagem da página: os textos são o objeto, a origem, o texto e o remetente. */
    fun recebeu(
        textos: Array<String>,
        principal: Boolean,
    ) {
        val (nome, origem, texto, deQuem) = textos
        val objeto = objetos[nome] ?: return
        val remetente = objeto.ultimo?.takeIf { it.quem == deQuem } ?: Remetente(nome, deQuem).also { objeto.ultimo = it }
        PonteDoAndroidX.entregar(objeto.ouvinte, vista, texto, Uri.parse(origem), principal, remetente.ponte)
    }

    /** Quem mandou uma mensagem: um objeto num documento. A resposta vai só a ele. */
    private inner class Remetente(
        objeto: String,
        val quem: String,
    ) {
        private var par: Any? = null

        val ponte =
            PonteDoAndroidX.atender("androidx.webkit.JavaScriptReplyProxy") { metodo, argumentos ->
                when (metodo) {
                    "postMessage" -> Motor.nativeResponderMensagem(pagina, objeto, quem, argumentos[0] as String)

                    // O lado do AndroidX guarda aqui o objeto dele, para dar sempre o mesmo ao app.
                    "getOrCreatePeer" -> par ?: (argumentos[0] as java.util.concurrent.Callable<*>).call().also { par = it }

                    else -> throw NaoAtendido.falha("androidx.webkit.JavaScriptReplyProxy", metodo)
                }
            }
    }
}
