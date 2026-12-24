// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hellorede

import okhttp3.Dns
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString
import java.net.InetAddress
import java.net.URL
import java.time.Duration
import java.util.Properties
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLHandshakeException

/**
 * O que um app faz com a rede, contra o servidor de teste: cada prova devolve o que aconteceu, com a
 * exceção que o app recebe quando a rede ou o certificado não servem. As portas não aparecem. [aoPerder]
 * recebe o fim da conexão que fica aberta depois das provas.
 */
class Provas(
    private val servidor: Properties,
    private val aoPerder: (String) -> Unit,
) {
    /** Os nomes que o servidor de teste atende levam a este computador, sem consulta. */
    private val nomes =
        object : Dns {
            override fun lookup(hostname: String): List<InetAddress> =
                if (hostname.endsWith(".invalid") && hostname != INEXISTENTE) {
                    listOf(InetAddress.getByAddress(hostname, byteArrayOf(127, 0, 0, 1)))
                } else {
                    Dns.SYSTEM.lookup(hostname)
                }
        }

    private val cliente =
        OkHttpClient
            .Builder()
            .dns(nomes)
            .connectTimeout(PRAZO)
            .readTimeout(PRAZO)
            .build()

    /** Para as portas que não respondem, em que esperar mais não muda nada. */
    private val semPaciencia =
        cliente
            .newBuilder()
            .connectTimeout(PRAZO_CURTO)
            .readTimeout(PRAZO_CURTO)
            .build()

    val todas: List<Pair<String, () -> String>> =
        listOf(
            "HTTPS pelo HttpsURLConnection" to { peloSistema("https://localhost:${porta("certo")}/ola") },
            "HTTPS pelo OkHttp" to { peloOkHttp("https://localhost:${porta("certo")}/ola") },
            "HTTP em texto claro, onde o app permite" to { peloOkHttp("http://127.0.0.1:${porta("claro")}/ola") },
            "HTTP em texto claro, onde não permite" to { recusado { peloOkHttp("http://localhost:${porta("claro")}/ola") } },
            "WebSocket sem TLS" to { conversar("ws://127.0.0.1:${porta("claro")}/eco") },
            "WebSocket com TLS" to { conversar("wss://localhost:${porta("certo")}/eco") },
            "autoridade do usuário, onde o app a aceita" to { peloOkHttp("https://usuario.invalid:${porta("usuario")}/ola") },
            "autoridade do usuário, onde não" to { recusado { peloOkHttp("https://localhost:${porta("usuario")}/ola") } },
            "autoridade desconhecida" to { recusado { peloOkHttp("https://localhost:${porta("desconhecido")}/ola") } },
            "certificado recusado no Mac" to { recusado { peloOkHttp("https://localhost:${porta("recusado")}/ola") } },
            "certificado vencido" to { recusado { peloOkHttp("https://localhost:${porta("vencido")}/ola") } },
            "certificado de outro nome" to { recusado { peloOkHttp("https://localhost:${porta("outro")}/ola") } },
            "o mesmo, pelo HttpsURLConnection" to { recusado { peloSistema("https://localhost:${porta("outro")}/ola") } },
            "conexão recusada" to { recusado { peloOkHttp("https://localhost:${porta("fechada")}/ola") } },
            "tempo esgotado ao conectar" to { recusado { peloOkHttp("http://127.0.0.1:${porta("cheia")}/ola", semPaciencia) } },
            "tempo esgotado ao ler" to { recusado { peloOkHttp("http://127.0.0.1:${porta("muda")}/ola", semPaciencia) } },
            "nome inexistente" to { recusado { peloOkHttp("https://$INEXISTENTE/ola") } },
            "WebSocket que fica aberto" to ::manterAberto,
        )

    @Volatile
    private var aberto: WebSocket? = null

    fun fechar() {
        aberto?.cancel()
    }

    private fun porta(nome: String): String = checkNotNull(servidor.getProperty(nome)) { "sem a porta $nome" }

    private fun peloSistema(endereco: String): String {
        val conexao = URL(endereco).openConnection() as HttpsURLConnection
        try {
            conexao.connectTimeout = PRAZO.toMillis().toInt()
            conexao.readTimeout = PRAZO.toMillis().toInt()
            val texto = conexao.inputStream.use { it.readBytes().decodeToString() }
            return "${conexao.responseCode} $texto, por ${conexao.cipherSuite}"
        } finally {
            conexao.disconnect()
        }
    }

    private fun peloOkHttp(
        endereco: String,
        cliente: OkHttpClient = this.cliente,
    ): String =
        cliente.newCall(Request.Builder().url(endereco).build()).execute().use {
            "${it.code} ${it.body!!.string()}, por ${it.handshake?.tlsVersion?.javaName ?: "texto claro"}"
        }

    /** Um texto fora do ASCII e um bloco binário maior que um quadro voltam iguais, e o fim é combinado. */
    private fun conversar(endereco: String): String {
        val bloco = ByteArray(TAMANHO_DO_BLOCO) { (it * 31).toByte() }.toByteString()
        val fim = CompletableFuture<String>()
        val ouvinte =
            object : WebSocketListener() {
                private val recebido = mutableListOf<String>()

                override fun onOpen(
                    webSocket: WebSocket,
                    response: Response,
                ) {
                    webSocket.send(TEXTO)
                    webSocket.send(bloco)
                }

                override fun onMessage(
                    webSocket: WebSocket,
                    text: String,
                ) {
                    recebido += if (text == TEXTO) "texto igual" else "texto diferente: $text"
                }

                override fun onMessage(
                    webSocket: WebSocket,
                    bytes: ByteString,
                ) {
                    recebido += if (bytes == bloco) "${bytes.size} bytes iguais" else "${bytes.size} bytes diferentes"
                    webSocket.close(FIM_NORMAL, "tchau")
                }

                override fun onClosed(
                    webSocket: WebSocket,
                    code: Int,
                    reason: String,
                ) {
                    fim.complete("${recebido.joinToString(", ")}, fim $code $reason")
                }

                override fun onFailure(
                    webSocket: WebSocket,
                    t: Throwable,
                    response: Response?,
                ) {
                    fim.completeExceptionally(t)
                }
            }
        cliente.newWebSocket(Request.Builder().url(endereco).build(), ouvinte)
        return fim.get(PRAZO.toMillis(), TimeUnit.MILLISECONDS)
    }

    /** Um WebSocket com TLS que o servidor aceitou e em que ninguém fala enquanto o app está parado. */
    private fun manterAberto(): String {
        val aceita = CompletableFuture<Unit>()
        val ouvinte =
            object : WebSocketListener() {
                override fun onOpen(
                    webSocket: WebSocket,
                    response: Response,
                ) {
                    aceita.complete(Unit)
                }

                override fun onFailure(
                    webSocket: WebSocket,
                    t: Throwable,
                    response: Response?,
                ) {
                    if (!aceita.completeExceptionally(t)) {
                        val origem = generateSequence(t) { it.cause }.last()
                        aoPerder("WebSocket perdido: ${origem.javaClass.simpleName}: ${origem.message}")
                    }
                }
            }
        // Sem prazo de leitura, como o WebSocket do React Native.
        val semPrazo = cliente.newBuilder().readTimeout(Duration.ZERO).build()
        aberto = semPrazo.newWebSocket(Request.Builder().url("wss://localhost:${porta("certo")}/eco").build(), ouvinte)
        aceita.get(PRAZO.toMillis(), TimeUnit.MILLISECONDS)
        return "aberto"
    }

    /** O tipo da exceção, com o da causa de tudo, que é quem diz o motivo do certificado. */
    private fun recusado(tentar: () -> String): String =
        try {
            "NÃO FOI RECUSADO: ${tentar()}"
        } catch (e: java.io.IOException) {
            val origem = generateSequence<Throwable>(e) { it.cause }.last()
            listOfNotNull(e, origem.takeIf { e is SSLHandshakeException }).joinToString(", por ") { it.javaClass.simpleName }
        }

    private companion object {
        const val INEXISTENTE = "nao-existe.invalid"
        const val TEXTO = "Olá, ação €😀!"
        const val TAMANHO_DO_BLOCO = 200_000
        const val FIM_NORMAL = 1000
        val PRAZO: Duration = Duration.ofSeconds(20)
        val PRAZO_CURTO: Duration = Duration.ofSeconds(1)
    }
}
