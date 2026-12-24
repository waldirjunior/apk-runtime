// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.system.ErrnoException
import android.system.OsConstants.EACCES
import android.system.OsConstants.ENETUNREACH
import java.io.IOException
import java.net.ConnectException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.net.URL
import java.net.UnknownHostException
import java.nio.ByteBuffer
import java.nio.channels.DatagramChannel
import java.nio.channels.SocketChannel

/**
 * O processo não tem rede (Degrau 5; ADR 0042): nome de fora não é consultado, endereço de fora é inalcançável,
 * com as exceções de um Android sem rede, e o próprio computador continua acessível. Os endereços são
 * os reservados para documentação (RFC 5737 e 3849), e o nome, o de teste (RFC 6761).
 *
 * Argumentos: o pacote e as portas de TCP e de UDP em que o teste atende.
 */
object TestesSemRede {
    private const val NOME = "servidor.invalid"
    private const val INALCANCAVEL = "Network is unreachable"
    private const val PRAZO_MS = 2000
    private const val PORTA_ESCOLHIDA = 49_321
    private val fora = listOf("192.0.2.1", "2001:db8::1").map { InetSocketAddress(it, 443) }

    private fun desconhecido(
        operacao: String,
        chamar: () -> Unit,
    ) {
        try {
            chamar()
        } catch (e: UnknownHostException) {
            println("ok $operacao: ${e.message}")
            return
        }
        throw AssertionError("$operacao resolveu o nome")
    }

    /** Os canais do NIO não trazem o ErrnoException: a mensagem deles é o texto do erro. */
    private fun semRota(e: IOException) = e is SocketException && e.message == INALCANCAVEL

    private fun inalcancavel(
        operacao: String,
        esperada: (IOException) -> Boolean = { e -> (e.cause as? ErrnoException)?.errno == ENETUNREACH },
        chamar: (InetSocketAddress) -> Unit,
    ) {
        for (destino in fora) {
            try {
                chamar(destino)
            } catch (e: IOException) {
                check(esperada(e)) { "$operacao: $e, por ${e.cause}" }
                continue
            }
            throw AssertionError("$operacao saiu para $destino")
        }
        println("ok $operacao: rede inalcançável, em IPv4 e IPv6")
    }

    /** O teste atende nas duas portas e devolve o byte que recebe mais um. */
    private fun esteComputador(
        portaTcp: Int,
        portaUdp: Int,
    ) {
        val aqui = InetAddress.getAllByName("localhost").first { it is Inet4Address }
        Socket().use { cliente ->
            cliente.connect(InetSocketAddress(aqui, portaTcp), PRAZO_MS)
            cliente.getOutputStream().write(7)
            check(cliente.getInputStream().read() == 8)
        }
        DatagramSocket().use { cliente ->
            cliente.soTimeout = PRAZO_MS
            cliente.send(DatagramPacket(byteArrayOf(9), 1, aqui, portaUdp))
            val recebido = DatagramPacket(ByteArray(1), 1)
            cliente.receive(recebido)
            check(recebido.data[0].toInt() == 10)
        }
        println("ok este computador: TCP e UDP por loopback")
    }

    /** O app não escuta, nem neste computador (ADR 0042). */
    private fun escutar() {
        for (abrir in listOf(
            { ServerSocket(0, 1, InetAddress.getByName("localhost")) },
            { ServerSocket(0) },
            { DatagramSocket(PORTA_ESCOLHIDA) },
            { DatagramSocket(0, InetAddress.getLoopbackAddress()) },
        )) {
            try {
                abrir().close()
            } catch (e: SocketException) {
                check((e.cause as? ErrnoException)?.errno == EACCES) { "$e, por ${e.cause}" }
                continue
            }
            throw AssertionError("o app escutou")
        }
        println("ok escutar: recusado, em qualquer porta e neste computador")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        desconhecido("InetAddress.getAllByName") { InetAddress.getAllByName(NOME) }
        desconhecido("URL.openStream") { URL("https://$NOME/").openStream().close() }
        inalcancavel("Socket.connect") { destino -> Socket().use { it.connect(destino, PRAZO_MS) } }
        inalcancavel("SocketChannel.connect", { it is ConnectException && semRota(it) }) { destino ->
            SocketChannel.open().use { it.connect(destino) }
        }
        inalcancavel("DatagramSocket.send") { destino -> DatagramSocket().use { it.send(DatagramPacket(ByteArray(1), 1, destino)) } }
        inalcancavel("DatagramChannel.send", ::semRota) { destino ->
            DatagramChannel.open().use { it.send(ByteBuffer.allocate(1), destino) }
        }
        val endereco = InetAddress.getByName(fora[0].address.hostAddress)
        check(endereco.canonicalHostName == endereco.hostAddress) { endereco.canonicalHostName }
        println("ok nome de um endereço de fora: o próprio endereço")
        esteComputador(argumentos[1].toInt(), argumentos[2].toInt())
        escutar()
    }
}
