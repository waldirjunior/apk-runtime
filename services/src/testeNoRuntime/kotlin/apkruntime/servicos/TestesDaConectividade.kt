// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.Manifest.permission.ACCESS_NETWORK_STATE
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET
import android.net.NetworkCapabilities.NET_CAPABILITY_NOT_METERED
import android.net.NetworkCapabilities.NET_CAPABILITY_VALIDATED
import android.net.NetworkCapabilities.TRANSPORT_CELLULAR
import android.net.NetworkCapabilities.TRANSPORT_ETHERNET
import android.net.NetworkCapabilities.TRANSPORT_WIFI
import android.net.NetworkRequest
import android.os.Handler
import android.os.HandlerThread
import android.os.ParcelFileDescriptor
import apkruntime.servicos.Rede.Transporte
import java.io.File
import java.io.IOException
import java.net.ConnectException
import java.net.Socket
import java.net.SocketException
import java.util.concurrent.CompletableFuture
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/**
 * O contrato do serviço de conectividade com rede (Degrau 6, D6.2), pelo ConnectivityManager do
 * framework, com a rede dos testes caindo e voltando. O de um processo sem rede está em
 * TestesDosServicosDoApp. Argumentos: o APK, com ACCESS_NETWORK_STATE no manifesto, e a porta de um
 * servidor deste computador que devolve o que recebe.
 */
object TestesDaConectividade {
    private const val PRAZO_S = 10L
    private const val SEM_AVISO_MS = 300L

    /** O tempo para a outra thread chegar à leitura; se ela ainda não chegou, o resultado é o mesmo. */
    private const val LENDO_MS = 100L
    private const val RECONEXOES = 200
    private const val OUTRO = "192.0.2.7/24"
    private val avisos by lazy {
        Handler(
            HandlerThread("avisos")
                .apply {
                    isDaemon = true
                    start()
                }.looper,
        )
    }

    /** Quem acompanha uma rede, com os avisos na ordem em que chegaram. */
    private class Ouvinte : ConnectivityManager.NetworkCallback() {
        val recebidos = LinkedBlockingQueue<String>()

        override fun onAvailable(rede: Network) = anotar("disponível ${rede.netId}")

        override fun onCapabilitiesChanged(
            rede: Network,
            capacidades: NetworkCapabilities,
        ) = anotar("capacidades ${rede.netId}: ${descrever(capacidades)}")

        override fun onLinkPropertiesChanged(
            rede: Network,
            ligacao: LinkProperties,
        ) = anotar("ligação ${rede.netId}: ${ligacao.interfaceName}")

        override fun onBlockedStatusChanged(
            rede: Network,
            bloqueada: Boolean,
        ) = anotar("bloqueada ${rede.netId}: $bloqueada")

        override fun onLost(rede: Network) = anotar("perdida ${rede.netId}")

        private fun anotar(aviso: String) {
            recebidos += aviso
        }

        fun esperar(vararg esperados: String) {
            for (esperado in esperados) {
                val recebido = recebidos.poll(PRAZO_S, TimeUnit.SECONDS)
                check(recebido == esperado) { "esperava \"$esperado\" e veio \"$recebido\"" }
            }
        }

        fun nadaMais() {
            val recebido = recebidos.poll(SEM_AVISO_MS, TimeUnit.MILLISECONDS)
            check(recebido == null) { "não esperava \"$recebido\"" }
        }
    }

    private fun descrever(capacidades: NetworkCapabilities): String {
        val porOnde =
            mapOf(TRANSPORT_WIFI to "Wi-Fi", TRANSPORT_CELLULAR to "celular", TRANSPORT_ETHERNET to "cabo")
                .filterKeys(capacidades::hasTransport)
                .values
                .single()
        check(capacidades.hasCapability(NET_CAPABILITY_INTERNET) && capacidades.hasCapability(NET_CAPABILITY_VALIDATED))
        return "$porOnde, ${if (capacidades.hasCapability(NET_CAPABILITY_NOT_METERED)) "livre" else "tarifada"}"
    }

    private fun inicio(
        numero: Int,
        capacidades: String,
    ) = arrayOf("disponível $numero", "capacidades $numero: $capacidades", "ligação $numero: lo0", "bloqueada $numero: false")

    private fun perguntas(gerente: ConnectivityManager) {
        val rede = checkNotNull(gerente.activeNetwork)
        check(gerente.allNetworks.toList() == listOf(rede))
        check(descrever(gerente.getNetworkCapabilities(rede)!!) == "Wi-Fi, livre" && !gerente.isActiveNetworkMetered)
        val ligacao = gerente.getLinkProperties(rede)!!
        check(ligacao.interfaceName == "lo0" && ligacao.addresses.any { it.isLoopbackAddress }) { "$ligacao" }
        check(gerente.getNetworkCapabilities(Network(rede.netId + 1)) == null)
        println("ok a rede ativa, com o transporte, a interface e os endereços dela; outra, nula")
        @Suppress("DEPRECATION")
        val informacao = gerente.activeNetworkInfo!!
        @Suppress("DEPRECATION")
        check(informacao.isConnected && informacao.isAvailable && informacao.type == ConnectivityManager.TYPE_WIFI)
        @Suppress("DEPRECATION")
        check(gerente.getNetworkInfo(ConnectivityManager.TYPE_MOBILE) == null && gerente.allNetworkInfo.size == 1)
        println("ok NetworkInfo: conectada, por Wi-Fi")
    }

    private fun mudancas(gerente: ConnectivityManager) {
        val primeira = gerente.activeNetwork!!.netId
        val padrao = Ouvinte()
        val qualquer = Ouvinte()
        val soCelular = Ouvinte()
        gerente.registerDefaultNetworkCallback(padrao, avisos)
        gerente.registerNetworkCallback(NetworkRequest.Builder().build(), qualquer, avisos)
        gerente.registerNetworkCallback(NetworkRequest.Builder().addTransportType(TRANSPORT_CELLULAR).build(), soCelular, avisos)
        for (ouvinte in listOf(padrao, qualquer)) ouvinte.esperar(*inicio(primeira, "Wi-Fi, livre"))
        soCelular.nadaMais()
        println("ok quem se registra recebe a rede que há, se ela serve")

        Rede.sintetizar("lo0", Transporte.WIFI, tarifada = true)
        for (ouvinte in listOf(padrao, qualquer)) ouvinte.esperar("capacidades $primeira: Wi-Fi, tarifada")
        check(gerente.isActiveNetworkMetered)
        println("ok a mesma rede passa a ser tarifada: só as capacidades mudam")

        Rede.sintetizarQueda()
        for (ouvinte in listOf(padrao, qualquer)) ouvinte.esperar("perdida $primeira")
        check(gerente.activeNetwork == null && gerente.getNetworkCapabilities(Network(primeira)) == null)
        println("ok a rede cai: perdida, e nenhuma ativa")

        Rede.sintetizar("lo0", Transporte.CABO, tarifada = false)
        for (ouvinte in listOf(padrao, qualquer)) ouvinte.esperar(*inicio(primeira + 1, "cabo, livre"))
        println("ok a rede volta: outra, com outro número")

        Rede.sintetizar("lo0", Transporte.CELULAR, tarifada = true)
        padrao.esperar(*inicio(primeira + 2, "celular, tarifada"))
        qualquer.esperar(*inicio(primeira + 2, "celular, tarifada"), "perdida ${primeira + 1}")
        soCelular.esperar(*inicio(primeira + 2, "celular, tarifada"))
        println("ok de uma rede para outra: a padrão só troca, e quem acompanha todas vê a antiga sair")

        gerente.unregisterNetworkCallback(qualquer)
        Rede.sintetizarQueda()
        for (ouvinte in listOf(padrao, soCelular)) ouvinte.esperar("perdida ${primeira + 2}")
        for (ouvinte in listOf(padrao, qualquer, soCelular)) ouvinte.nadaMais()
        println("ok quem sai não recebe mais nada")
    }

    private fun enderecos(
        gerente: ConnectivityManager,
        servico: ServicoDeConectividade,
    ) {
        val antiga = Rede.esperar(0)
        Rede.sintetizar("lo0", Transporte.WIFI, tarifada = false)
        val rede = gerente.activeNetwork!!.netId
        val padrao = Ouvinte()
        gerente.registerDefaultNetworkCallback(padrao, avisos)
        padrao.esperar(*inicio(rede, "Wi-Fi, livre"))

        Rede.sintetizar("lo0", Transporte.WIFI, tarifada = false, Rede.DESTE_COMPUTADOR + OUTRO)
        padrao.esperar("ligação $rede: lo0")
        check(gerente.getLinkProperties(gerente.activeNetwork)!!.linkAddresses.any { "$it" == OUTRO })
        Rede.sintetizar("lo0", Transporte.WIFI, tarifada = false, listOf("198.51.100.7/24"))
        padrao.esperar(*inicio(rede + 1, "Wi-Fi, livre"))
        padrao.nadaMais()
        println("ok um endereço a mais: só a ligação muda; outro no lugar de todos: outra rede")

        servico.avisar(antiga)
        padrao.nadaMais()
        gerente.unregisterNetworkCallback(padrao)
        println("ok uma situação antiga não chega a quem já viu a seguinte")
    }

    /** O que uma leitura que espera na conexão recebe depois de [acabar]. */
    private fun erroDaLeitura(
        conexao: Socket,
        acabar: () -> Unit,
    ): String {
        val fim = CompletableFuture<String>()
        thread(isDaemon = true) {
            fim.complete(
                try {
                    "leu ${conexao.getInputStream().read()}"
                } catch (e: SocketException) {
                    "${e.javaClass.simpleName}: ${e.message}"
                },
            )
        }
        Thread.sleep(LENDO_MS)
        acabar()
        return fim.get(PRAZO_S, TimeUnit.SECONDS)
    }

    /** As conexões com o servidor de eco do teste, que fica nesta [porta]. */
    private fun conexoes(porta: Int) {
        val rede = { enderecos: List<String> -> Rede.sintetizar("lo0", Transporte.WIFI, tarifada = false, enderecos) }
        val conectar = { Socket("127.0.0.1", porta) }
        rede(Rede.DESTE_COMPUTADOR)
        println("ok fechar de outra thread acorda a leitura: ${conectar().let { erroDaLeitura(it, it::close) }}")

        val aoCair = conectar().use { erroDaLeitura(it, Rede::sintetizarQueda) }
        try {
            conectar().close()
            throw AssertionError("conectou sem rede")
        } catch (e: ConnectException) {
            println("ok a rede cai, e a leitura acorda: $aoCair")
            println("ok conectar sem rede: ${e.javaClass.simpleName}")
        }

        rede(Rede.DESTE_COMPUTADOR)
        conectar().use { conexao ->
            rede(Rede.DESTE_COMPUTADOR + OUTRO)
            conexao.getOutputStream().write(1)
            check(conexao.getInputStream().read() == 1)
            val erro = erroDaLeitura(conexao) { rede(listOf(OUTRO)) }
            println("ok um endereço a mais não derruba a conexão")
            println("ok outro no lugar do dela derruba: $erro")
        }

        fun reconectar() {
            rede(Rede.DESTE_COMPUTADOR)
            conectar().use {
                Rede.sintetizarQueda()
                check(runCatching { it.getInputStream().read() }.isFailure)
            }
        }
        // O próximo descritor é o menor livre: ele cresce com os que sobram.
        val proximo = { ParcelFileDescriptor.open(File("/dev/null"), ParcelFileDescriptor.MODE_READ_ONLY).use { it.fd } }
        reconectar()
        val antes = proximo()
        repeat(RECONEXOES) { reconectar() }
        check(proximo() == antes) { "o próximo descritor era $antes e é ${proximo()}" }
        println("ok $RECONEXOES reconexões sem descritor sobrando")
    }

    private fun ligacao(gerente: ConnectivityManager) {
        Rede.sintetizar("lo0", Transporte.WIFI, tarifada = false)
        val rede = gerente.activeNetwork!!
        check(gerente.bindProcessToNetwork(rede) && gerente.boundNetworkForProcess == rede)
        Socket().use(rede::bindSocket)
        check(gerente.bindProcessToNetwork(null) && gerente.boundNetworkForProcess == null)
        val antiga = Network(rede.netId - 1)
        check(!gerente.bindProcessToNetwork(antiga))
        try {
            Socket().use(antiga::bindSocket)
            throw AssertionError("ligou a uma rede que caiu")
        } catch (e: IOException) {
            println("ok ligar o processo e um socket à rede de agora; a uma que caiu, ${e.javaClass.simpleName}")
        }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val raiz = RecursosDoSistema.instalar().parentFile.parentFile
        val registro = RegistroDeServicos.instalar()
        registro.registrar(ServicoDePermissoes.NOME, ServicoDePermissoes(File(raiz, "etc/permissions/platform.xml")))
        val apk = LeitorDeApk.ler(File(argumentos[0]))
        check(apk.permissoes.decisao(ACCESS_NETWORK_STATE) == PackageManager.PERMISSION_GRANTED)
        val servico = ServicoDeConectividade(apk.permissoes).apply { acompanhar() }
        registro.registrar(ServicoDeConectividade.NOME, servico)
        val contexto =
            object : ContextWrapper(null) {
                override fun getApplicationContext(): Context = this

                override fun getOpPackageName(): String = apk.pacote

                override fun getPackageName(): String = apk.pacote

                override fun getAttributionTag(): String? = null
            }
        val gerente = ConnectivityManager(contexto, servico)
        perguntas(gerente)
        mudancas(gerente)
        enderecos(gerente, servico)
        ligacao(gerente)
        conexoes(porta = argumentos[1].toInt())
    }
}
