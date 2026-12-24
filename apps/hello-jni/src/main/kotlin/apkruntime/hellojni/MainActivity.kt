// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hellojni

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Bundle
import android.util.Log
import android.widget.TextView
import com.facebook.soloader.SoLoader

/**
 * A Activity do app do Degrau 2: exercita uma capacidade nativa por linha, mostra o resultado na tela
 * e emite um marcador de log para cada uma ("<capacidade>: ok" ou o que falhou).
 */
class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        val linhas =
            capacidades().map { (nome, exercitar) ->
                val resultado = runCatching(exercitar).getOrElse { it.toString() }
                Log.i(TAG, "$nome: $resultado")
                "$nome: $resultado"
            }
        findViewById<TextView>(R.id.resultado).text = linhas.joinToString("\n")
        Log.i(TAG, "fim: ${linhas.count { it.endsWith(": ok") }} de ${linhas.size}")
    }

    private fun capacidades(): List<Pair<String, () -> String>> =
        listOf(
            "texto e número" to {
                esperar("Olá, ação €😀!", Nativo.saudacao("ação €😀")) and esperar(-1L shl 40, Nativo.dobro(-1L shl 39))
            },
            "chamadas ao Java" to { Nativo.chamarJava(Chamado("java:")) },
            "função com muitos argumentos" to {
                Nativo.muitosArgumentos(
                    -1,
                    1L shl 40,
                    "três",
                    true,
                    -5,
                    -600,
                    '\uFFFE',
                    8,
                    -9L,
                    10.5f,
                    11.25,
                    true,
                    -13,
                    14.125,
                )
            },
            "função registrada no JNI_OnLoad" to { esperar(43, Nativo.registrada(42)) },
            "métodos rápidos e críticos" to ::rapidosECriticos,
            "threads" to Nativo::threads,
            "exceção entre bibliotecas" to Nativo::excecaoEntreBibliotecas,
            "arquivos" to { Nativo.arquivos(filesDir.path) },
            "log e formatação" to Nativo::registroEFormatacao,
            "asset" to { esperar("Texto do asset: ação nativa.\n", Nativo.lerAsset(assets, "saudacao.txt")) },
            "bitmap" to ::bitmap,
            "dlopen e dlsym" to Nativo::ligacaoDinamica,
            "página, relógios e aleatório" to Nativo::sistema,
            "biblioteca de sistema pelo SoLoader" to { esperar(true, SoLoader.loadLibrary("log")) },
        )

    /** `@FastNative` e `@CriticalNative`, pelo nome e registrada, com argumentos que vão para a pilha. */
    private fun rapidosECriticos(): String {
        val rapida = Nativo.rapida("três", -1, 1L shl 40, 2.5, -4, 5, -600, 7, true, -9)
        // Cada argumento vezes a posição dele, somados.
        val critica = Nativo.critica(-1, 1L shl 40, 3.0, 4, 5, 6, 7, 8, 9, -10, -1100, 12, 1L shl 41)
        val posicoes = listOf(-1L, 1L shl 40, 3, 4, 5, 6, 7, 8, 9, -10, -1100, 12, 1L shl 41)
        return esperar("três -1 1099511627776 2.5 -4 5 -600 7 1 -9", rapida) and
            esperar(posicoes.withIndex().sumOf { (i, valor) -> (i + 1) * valor }, critica) and
            esperar(3.25, Nativo.criticaRegistrada(-1, 4.25))
    }

    private fun bitmap(): String {
        val bitmap = Bitmap.createBitmap(LARGURA, ALTURA, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(Color.rgb(0x11, 0x22, 0x33))
        val pintado = Nativo.pintarBitmap(bitmap)
        if (pintado != OK) return pintado
        for (y in 0 until ALTURA) {
            for (x in 0 until LARGURA) {
                val falha = esperar(Color.argb(255, x, y, 200), bitmap.getPixel(x, y))
                if (falha != OK) return "($x, $y): $falha"
            }
        }
        return OK
    }

    private fun esperar(
        esperado: Any,
        obtido: Any,
    ): String = if (esperado == obtido) OK else "esperado $esperado, veio $obtido"

    /** O primeiro que falhou, ou "ok". */
    private infix fun String.and(outro: String): String = if (this == OK) outro else this

    companion object {
        const val TAG = "HelloJni"
        const val OK = "ok"
        const val LARGURA = 7
        const val ALTURA = 5
    }
}
