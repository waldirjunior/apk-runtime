// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.webkit.WebView
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit

private const val INTERVALO_MS = 20L

/** O resultado do script na página do app, em JSON. */
internal fun AppEmTeste.avaliar(
    pagina: WebView,
    script: String,
): String {
    val resultado = CompletableFuture<String>()
    naPrincipal { pagina.evaluateJavascript(script, resultado::complete) }
    return resultado.get(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)
}

internal fun AppEmTeste.esperarNaPagina(
    pagina: WebView,
    script: String,
    esperado: String,
) {
    val limite = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(AppEmTeste.PRAZO_MS)
    while (true) {
        val obtido = avaliar(pagina, script)
        if (obtido == esperado) return
        check(System.nanoTime() < limite) { "$script deu $obtido, esperava $esperado" }
        Thread.sleep(INTERVALO_MS)
    }
}

/** A página do hello-webview pronta para um clique: o Chromium descarta os de antes da primeira pintura. */
internal fun AppEmTeste.esperarPagina(pagina: WebView) {
    esperar("a página carregada") { pagina.title == "Grade de texto" && pagina.progress == 100 }
    esperarNaPagina(pagina, "linhas.at(0)", "\"Digite aqui: ação, útil, 日本.\"")
    esperarNaPagina(pagina, "performance.getEntriesByName('first-contentful-paint').length", "1")
}
