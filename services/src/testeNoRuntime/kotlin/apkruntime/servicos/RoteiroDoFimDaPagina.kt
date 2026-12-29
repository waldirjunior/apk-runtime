// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.SystemClock
import android.webkit.WebView
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.system.exitProcess

/**
 * O que uma página guardou logo antes de o app fechar (scripts/teste_fim_da_pagina.py), num WebView do
 * teste dentro do hello-webview instalado. Numa abertura ela grava um valor no localStorage, num cookie e
 * no IndexedDB, e o app fecha do jeito pedido; na seguinte, outra página lê os três.
 *
 * Argumentos: o APK da Instalação e `ler`, com o número de páginas, ou o jeito de fechar, com o valor a
 * gravar e a pausa em milissegundos entre a gravação e o fechamento.
 */
object RoteiroDoFimDaPagina {
    private enum class Fim(
        val paginas: Int = 1,
    ) {
        /** O botão de fechar da janela. */
        JANELA,

        /** Sair do app (Cmd+Q). */
        SAIR,

        /** O Mac manda sair, no fim da sessão ou ao desligar, ou o usuário, pelo Dock. */
        SESSAO,

        /** Quem chama manda SIGTERM ao processo. */
        SINAL,

        /** A própria Activity, por finish(). */
        ACTIVITY,

        /** O app chama System.exit na thread de interface. */
        SYSTEM_EXIT,

        /** O botão de fechar, com o script da página num laço que não acaba. */
        OCUPADA,

        /** O botão de fechar, depois de quem chama matar o processo da página. */
        MORTA,

        /** O botão de fechar, com três páginas abertas. */
        VARIAS(paginas = 3),

        /** O botão de fechar, com a thread de interface do app parada. */
        PARADA,

        /** O botão de fechar, e o usuário abre o app de novo duas vezes antes de o processo sair. */
        REABERTO,

        /** O botão de fechar, e o motor das páginas para antes de desligar. O app termina. */
        MOTOR_PARADO,

        /** Quem chama manda SIGTERM, com a thread principal já parada: nem o app nem o motor terminam. */
        PRINCIPAL_PARADA,
    }

    private fun origem(numero: Int) = "https://pagina$numero.invalid/"

    private fun AppEmTeste.paginas(quantas: Int): List<PaginaDeTeste> =
        (0 until quantas).map { numero ->
            PaginaDeTeste(this) {
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
            }.apply {
                servir(origem(numero), "<title>$numero</title><p>página $numero")
                carregar(origem(numero))
            }
        }

    private fun AppEmTeste.gravar(
        fim: Fim,
        valor: String,
        pausaMs: Long,
    ) {
        // As páginas dividem o processo, e o app que não trata o fim dele termina junto, como no Android.
        if (fim == Fim.MORTA) naPrincipal { (layout.getChildAt(0) as WebView).destroy() }
        val paginas = paginas(fim.paginas)
        // Fechar a página espera a GPU acabar o que ela pediu, e o primeiro desenho é o mais demorado.
        for (pagina in paginas) {
            pagina.avaliar("requestAnimationFrame(() => requestAnimationFrame(() => { window.pintada = true })); 0")
            pagina.esperarNaPagina("window.pintada", "true")
        }
        for (pagina in paginas) {
            pagina.avaliar("$GRAVAR('$valor')")
            pagina.esperarNaPagina("window.gravou === true", "true")
        }
        when (fim) {
            Fim.OCUPADA -> {
                val pagina = paginas.single()
                pagina.naPrincipal { evaluateJavascript("console.log('ocupada'); while (true) {}", null) }
                pagina.esperar("console LOG ocupada")
            }

            Fim.MORTA -> {
                println("encerrar o processo da página")
                paginas.single().esperar("processo acabou,")
            }

            Fim.PRINCIPAL_PARADA -> {
                Hospedeiro.sintetizarPrincipalParada()
            }

            Fim.PARADA -> {
                val parou = CountDownLatch(1)
                atividade.window.decorView.post {
                    parou.countDown()
                    SystemClock.sleep(Long.MAX_VALUE)
                }
                parou.await()
            }

            else -> {
                Unit
            }
        }
        Thread.sleep(pausaMs)
        println("fim pedido: $fim")
        when (fim) {
            Fim.SAIR -> {
                Hospedeiro.sintetizarFechar(sair = true)
            }

            Fim.SESSAO -> {
                Hospedeiro.sintetizarFimDaSessao()
            }

            Fim.SINAL, Fim.PRINCIPAL_PARADA -> {
                Unit
            }

            Fim.ACTIVITY -> {
                naPrincipal { atividade.finish() }
            }

            Fim.SYSTEM_EXIT -> {
                naPrincipal { exitProcess(0) }
            }

            Fim.REABERTO -> {
                Hospedeiro.sintetizarFechar(sair = false)
                repeat(2) { Hospedeiro.sintetizarReabrir() }
            }

            Fim.MOTOR_PARADO -> {
                Hospedeiro.sintetizarFechar(sair = false)
                Hospedeiro.sintetizarPrincipalParada()
            }

            Fim.PARADA -> {
                val inicio = System.nanoTime()
                Hospedeiro.sintetizarFechar(sair = false)
                while ("visível" in Hospedeiro.descreverJanela()) Thread.sleep(1)
                println("janela fora em ${TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - inicio)} ms")
            }

            else -> {
                Hospedeiro.sintetizarFechar(sair = false)
            }
        }
        Thread.sleep(Long.MAX_VALUE)
    }

    private fun AppEmTeste.ler(quantas: Int) {
        for ((numero, pagina) in paginas(quantas).withIndex()) {
            pagina.avaliar(LER)
            pagina.esperarNaPagina("'indexedDB' in window.guardado", "true")
            val lido = pagina.avaliar("[guardado.localStorage, guardado.cookie, guardado.indexedDB].join(' ')")
            println("página $numero: ${lido.trim('"')}")
        }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            if (argumentos[1] == "ler") {
                ler(argumentos[2].toInt())
            } else {
                gravar(Fim.valueOf(argumentos[1]), argumentos[2], argumentos[3].toLong())
            }
        }
    }

    private const val GRAVAR = """
        (function (valor) {
          localStorage.setItem('valor', valor);
          document.cookie = 'valor=' + valor + '; max-age=86400';
          const pedido = indexedDB.open('banco', 1);
          pedido.onupgradeneeded = () => pedido.result.createObjectStore('valores');
          pedido.onsuccess = () => {
            const troca = pedido.result.transaction('valores', 'readwrite');
            troca.objectStore('valores').put(valor, 'valor');
            troca.oncomplete = () => { window.gravou = true; };
          };
        })"""

    private const val LER = """
        (function () {
          const guardado = (window.guardado = {
            localStorage: localStorage.getItem('valor') || 'nada',
            cookie: (document.cookie.match(/valor=([^;]*)/) || [])[1] || 'nada',
          });
          const pedido = indexedDB.open('banco', 1);
          pedido.onupgradeneeded = () => pedido.result.createObjectStore('valores');
          pedido.onsuccess = () => {
            const valor = pedido.result.transaction('valores').objectStore('valores').get('valor');
            valor.onsuccess = () => { guardado.indexedDB = valor.result || 'nada'; };
          };
        })()"""
}
