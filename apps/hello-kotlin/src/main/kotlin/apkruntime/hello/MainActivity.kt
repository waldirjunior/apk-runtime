// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hello

import android.app.Activity
import android.os.Bundle
import android.text.Editable
import android.text.TextWatcher
import android.util.Log
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.TextView

/**
 * A Activity do app do Degrau B: o layout com texto, botão e campo de texto, um contador em memória,
 * a preferência gravada em SharedPreferences (a saudação e quantas vezes a Activity foi criada, lida
 * da execução anterior) e um marcador de log em cada etapa do ciclo de vida, no clique, em cada mudança
 * do texto do campo e em cada tamanho do layout.
 */
class MainActivity : Activity() {
    private var contador = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        val texto = findViewById<TextView>(R.id.texto)
        findViewById<Button>(R.id.botao).setOnClickListener {
            contador++
            texto.text = getString(R.string.saudacao) + " ($contador)"
            Log.i(HelloApplication.TAG, "botão: $contador")
        }
        findViewById<EditText>(R.id.campo).addTextChangedListener(
            object : TextWatcher {
                override fun beforeTextChanged(
                    texto: CharSequence,
                    inicio: Int,
                    saem: Int,
                    entram: Int,
                ) = Unit

                override fun onTextChanged(
                    texto: CharSequence,
                    inicio: Int,
                    sairam: Int,
                    entraram: Int,
                ) = Unit

                override fun afterTextChanged(texto: Editable) {
                    Log.i(HelloApplication.TAG, "campo: $texto")
                }
            },
        )
        (texto.parent as View).addOnLayoutChangeListener {
            _,
            esquerda,
            topo,
            direita,
            fundo,
            esquerdaAntes,
            topoAntes,
            direitaAntes,
            fundoAntes,
            ->
            val tamanho = "${direita - esquerda}x${fundo - topo}"
            if (tamanho != "${direitaAntes - esquerdaAntes}x${fundoAntes - topoAntes}") {
                Log.i(HelloApplication.TAG, "layout: $tamanho px a ${resources.configuration.densityDpi} dpi")
            }
        }
        val preferencias = getSharedPreferences(PREFERENCIAS, MODE_PRIVATE)
        val execucao = preferencias.getInt(EXECUCOES, 0) + 1
        preferencias
            .edit()
            .putString(CHAVE, texto.text.toString())
            .putInt(EXECUCOES, execucao)
            .commit()
        Log.i(HelloApplication.TAG, "Activity.onCreate (execução $execucao)")
    }

    override fun onStart() {
        super.onStart()
        Log.i(HelloApplication.TAG, "Activity.onStart")
    }

    override fun onResume() {
        super.onResume()
        Log.i(HelloApplication.TAG, "Activity.onResume")
    }

    override fun onPause() {
        super.onPause()
        Log.i(HelloApplication.TAG, "Activity.onPause")
    }

    override fun onStop() {
        super.onStop()
        getSharedPreferences(PREFERENCIAS, MODE_PRIVATE).edit().putBoolean(PAROU, true).apply()
        Log.i(HelloApplication.TAG, "Activity.onStop")
    }

    override fun onDestroy() {
        super.onDestroy()
        Log.i(HelloApplication.TAG, "Activity.onDestroy")
    }

    companion object {
        const val PREFERENCIAS = "hello"
        const val CHAVE = "saudacao"
        const val EXECUCOES = "execucoes"
        const val PAROU = "parou"
    }
}
