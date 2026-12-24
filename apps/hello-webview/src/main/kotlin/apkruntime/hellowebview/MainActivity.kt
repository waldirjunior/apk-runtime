// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hellowebview

import android.app.Activity
import android.content.res.Configuration
import android.os.Bundle
import android.util.Log
import android.webkit.WebView
import android.widget.Button
import android.widget.TextView
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat

/**
 * A Activity do app do Degrau 4: uma página em tela cheia, servida pelo próprio app
 * ([PaginaDoApp]) num endereço https que não existe na rede, e uma barra nativa por cima dela. O botão
 * manda uma mensagem à página, e o que a página diz aparece na barra e no log.
 */
class MainActivity : Activity() {
    private lateinit var pagina: WebView
    private var paraAPagina: JavaScriptReplyProxy? = null
    private var avisos = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        pagina = findViewById(R.id.pagina)
        pagina.settings.javaScriptEnabled = true
        pagina.webViewClient = PaginaDoApp(assets)
        val origens = setOf(PaginaDoApp.ORIGEM)
        WebViewCompat.addDocumentStartJavaScript(pagina, "window.saudacaoDoApp = 'antes da página';", origens)
        WebViewCompat.addWebMessageListener(pagina, "ponte", origens) { _, mensagem, origem, principal, resposta ->
            paraAPagina = resposta
            receber(checkNotNull(mensagem.data), "$origem, quadro principal: $principal")
        }
        findViewById<Button>(R.id.botao).setOnClickListener {
            avisos++
            Log.i(TAG, "botão: aviso $avisos")
            paraAPagina?.postMessage("aviso $avisos do app")
        }
        pagina.loadUrl("${PaginaDoApp.ORIGEM}/")
        Log.i(TAG, "Activity.onCreate")
    }

    private fun receber(
        mensagem: String,
        deOnde: String,
    ) {
        Log.i(TAG, "mensagem: $mensagem ($deOnde)")
        if (mensagem.startsWith("tamanho ")) findViewById<TextView>(R.id.estado).text = mensagem.substringAfter(' ')
        if (mensagem.startsWith("pronta ")) pagina.requestFocus()
    }

    /** O sistema passou da aparência clara à escura: a Activity fica, e o tema dela é refeito. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        theme.applyStyle(R.style.Tema, true)
        super.onConfigurationChanged(newConfig)
    }

    override fun onResume() {
        super.onResume()
        pagina.onResume()
        Log.i(TAG, "Activity.onResume")
    }

    override fun onPause() {
        super.onPause()
        pagina.onPause()
        Log.i(TAG, "Activity.onPause")
    }

    override fun onDestroy() {
        super.onDestroy()
        pagina.destroy()
        Log.i(TAG, "Activity.onDestroy")
    }

    companion object {
        const val TAG = "HelloWebView"
    }
}
