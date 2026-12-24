// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.webkit.WebView
import apkruntime.servicos.AppEmTeste.Companion.PRAZO_MS
import java.io.File
import java.util.concurrent.TimeUnit

/**
 * O hello-webview aberto, parado e fechado (Degrau 4, D4.10): espera a página pronta na janela, digita um
 * texto nela, avisa que parou e, quando quem mede cria o arquivo combinado, fecha a janela como o usuário
 * faz. O app termina sozinho. Os processos são medidos de fora, parados e depois do fim
 * (tests/degrau-4-webview/).
 *
 * Argumentos: o APK da Instalação e o arquivo que pede o fechamento, na pasta de dados do app.
 */
object RoteiroDoWebView {
    private const val TEXTO = "ação é útil"

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            val pagina = naPrincipal { layout.getChildAt(0) as WebView }
            esperarPagina(pagina)
            println("ok página pronta")
            Hospedeiro.sintetizarFoco(true)
            clicar(caixa(pagina))
            esperar("a página com o foco") { pagina.isFocused }
            esperarNaPagina(pagina, "document.activeElement.id", "\"entrada\"")
            digitar(TEXTO)
            esperarNaPagina(pagina, "linhas.at(-1)", "\"$TEXTO\"")
            println("ok texto na página: \"$TEXTO\"")
            println("ok parado")
            val fechar = File(argumentos[1])
            val prazo = System.nanoTime() + TimeUnit.MINUTES.toNanos(REPOUSO_MAXIMO_MIN)
            while (!fechar.exists()) {
                check(System.nanoTime() < prazo) { "ninguém pediu para fechar em $REPOUSO_MAXIMO_MIN minutos" }
                Thread.sleep(ENTRE_CONSULTAS_MS)
            }
            println("ok fechando a janela")
            Hospedeiro.sintetizarFechar(false)
            Thread.sleep(PRAZO_MS)
            error("o app não terminou depois de a janela fechar")
        }
    }

    private const val REPOUSO_MAXIMO_MIN = 5L

    /** Longo para a consulta não pesar na CPU medida. */
    private const val ENTRE_CONSULTAS_MS = 1000L
}
