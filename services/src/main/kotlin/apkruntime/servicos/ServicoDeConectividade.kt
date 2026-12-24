// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.Manifest.permission.ACCESS_NETWORK_STATE
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.LinkAddress
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkInfo
import android.net.NetworkRequest
import android.net.ProxyInfo
import android.os.Bundle
import android.os.IBinder
import android.os.Message
import android.os.Messenger
import android.os.Parcelable
import apkruntime.servicos.gerado.IConnectivityManagerNaoAtendido
import kotlin.concurrent.thread

/**
 * O gerente de conectividade falso (serviço "connectivity", Degraus 5 e 6), no lugar do
 * ConnectivityService do system_server. Responde pela rede do processo ([Rede], ADR 0042): há uma ou
 * nenhuma, e ela é a ativa. Quem acompanha as redes recebe a que há ao se registrar e, depois, cada
 * mudança, na ordem do Android. Pedir uma rede (requestNetwork) e os demais métodos falham com o nome,
 * pela classe gerada.
 */
class ServicoDeConectividade(
    private val permissoes: PermissoesDoApp,
) : IConnectivityManagerNaoAtendido() {
    /** Quem acompanha as redes, com a última que ele viu e a versão dela. */
    private class Ouvinte(
        val pedido: NetworkRequest,
        val destino: Messenger,
        var vista: Rede.Ligada? = null,
        var versao: Long = 0,
    )

    private val ouvintes = mutableMapOf<Int, Ouvinte>()
    private var pedidos = 0

    /**
     * Passa a avisar as mudanças, até o fim do processo; [antesDosAvisos] roda a cada uma, antes de o app
     * saber dela.
     */
    fun acompanhar(antesDosAvisos: () -> Unit = {}) {
        thread(isDaemon = true, name = "Conectividade") {
            var situacao = Rede.esperar(0)
            while (true) {
                situacao = Rede.esperar(situacao.versao)
                antesDosAvisos()
                avisar(situacao)
            }
        }
    }

    /** Avisa todos os que acompanham as redes. */
    fun avisar(situacao: Rede.Situacao) = synchronized(ouvintes) { ouvintes.values.forEach { avisar(it, situacao) } }

    /**
     * Avisa o que mudou, para este ouvinte, da rede que ele viu para esta. Quem se registrou depois de
     * ela mudar de novo já viu a seguinte, e não volta atrás.
     */
    private fun avisar(
        ouvinte: Ouvinte,
        situacao: Rede.Situacao,
    ) {
        if (situacao.versao <= ouvinte.versao) return
        ouvinte.versao = situacao.versao
        val agora = situacao.ligada
        val antes = ouvinte.vista
        val serve = agora?.takeIf { ouvinte.pedido.canBeSatisfiedBy(capacidades(it)) }
        ouvinte.vista = serve
        when {
            serve == null -> {
                if (antes != null) mandar(ouvinte, ConnectivityManager.CALLBACK_LOST, antes)
            }

            antes == null || serve.numero != antes.numero -> {
                mandar(ouvinte, ConnectivityManager.CALLBACK_AVAILABLE, serve, capacidades(serve), ligacao(serve))
                // Quem acompanha a rede padrão só a vê passar de uma para a outra.
                if (antes != null && ouvinte.pedido.isListen) mandar(ouvinte, ConnectivityManager.CALLBACK_LOST, antes)
            }

            else -> {
                if (serve.tarifada != antes.tarifada) {
                    mandar(ouvinte, ConnectivityManager.CALLBACK_CAP_CHANGED, serve, capacidades(serve))
                }
                if (serve.enderecos != antes.enderecos) {
                    mandar(ouvinte, ConnectivityManager.CALLBACK_IP_CHANGED, serve, ligacao(serve))
                }
            }
        }
    }

    /** O aviso que o CallbackHandler do ConnectivityManager lê: cada objeto pelo nome da classe dele. */
    private fun mandar(
        ouvinte: Ouvinte,
        aviso: Int,
        rede: Rede.Ligada,
        vararg objetos: Parcelable,
    ) = ouvinte.destino.send(
        Message.obtain(null, aviso, SEM_BLOQUEIO, 0).apply {
            data =
                Bundle().apply {
                    for (objeto in listOf(ouvinte.pedido, Network(rede.numero), *objetos)) {
                        putParcelable(objeto.javaClass.simpleName, objeto)
                    }
                }
        },
    )

    private fun capacidades(rede: Rede.Ligada) =
        NetworkCapabilities().apply {
            addTransportType(
                when (rede.transporte) {
                    Rede.Transporte.WIFI -> NetworkCapabilities.TRANSPORT_WIFI
                    Rede.Transporte.CELULAR -> NetworkCapabilities.TRANSPORT_CELLULAR
                    Rede.Transporte.CABO -> NetworkCapabilities.TRANSPORT_ETHERNET
                },
            )
            CAPACIDADES.forEach(::addCapability)
            setCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED, !rede.tarifada)
        }

    /** A interface e os endereços deste computador nela. */
    private fun ligacao(rede: Rede.Ligada) =
        LinkProperties().apply {
            interfaceName = rede.interfaceDoSistema
            rede.enderecos.forEach { addLinkAddress(LinkAddress(it)) }
        }

    @Suppress("DEPRECATION")
    private fun informacao(rede: Rede.Ligada): NetworkInfo {
        val (tipo, nome) =
            when (rede.transporte) {
                Rede.Transporte.WIFI -> ConnectivityManager.TYPE_WIFI to "WIFI"
                Rede.Transporte.CELULAR -> ConnectivityManager.TYPE_MOBILE to "MOBILE"
                Rede.Transporte.CABO -> ConnectivityManager.TYPE_ETHERNET to "Ethernet"
            }
        return NetworkInfo(tipo, 0, nome, "").apply {
            setDetailedState(NetworkInfo.DetailedState.CONNECTED, null, null)
            setIsAvailable(true)
        }
    }

    private fun exigirPermissao() {
        if (permissoes.decisao(ACCESS_NETWORK_STATE) != PackageManager.PERMISSION_GRANTED) {
            throw SecurityException("ConnectivityService: o app não tem $ACCESS_NETWORK_STATE")
        }
    }

    /** A rede de agora, para quem tem a permissão de saber dela. */
    private fun agora(): Rede.Ligada? {
        exigirPermissao()
        return Rede.agora
    }

    private fun agora(rede: Network?): Rede.Ligada? = agora()?.takeIf { it.numero == rede?.netId }

    override fun getActiveNetwork(): Network? = agora()?.let { Network(it.numero) }

    override fun getAllNetworks(): Array<Network> = listOfNotNull(activeNetwork).toTypedArray()

    override fun getNetworkCapabilities(
        network: Network?,
        callingPackageName: String?,
        callingAttributionTag: String?,
    ): NetworkCapabilities? = agora(network)?.let(::capacidades)

    override fun getActiveLinkProperties(): LinkProperties? = agora()?.let(::ligacao)

    override fun getLinkProperties(network: Network?): LinkProperties? = agora(network)?.let(::ligacao)

    override fun getActiveNetworkInfo(): NetworkInfo? = agora()?.let(::informacao)

    override fun getAllNetworkInfo(): Array<NetworkInfo> = listOfNotNull(activeNetworkInfo).toTypedArray()

    override fun getNetworkInfo(networkType: Int): NetworkInfo? = activeNetworkInfo?.takeIf { it.type == networkType }

    /** Sem rede, o ConnectivityService responde pelo valor mais cauteloso: a rede é tarifada. */
    override fun isActiveNetworkMetered(): Boolean = agora()?.tarifada ?: true

    override fun getRestrictBackgroundStatusByCaller(): Int {
        exigirPermissao()
        return ConnectivityManager.RESTRICT_BACKGROUND_STATUS_DISABLED
    }

    /** Nenhum dos modos novos de entregar avisos, que só mudam como o ConnectivityService avisa. */
    override fun getEnabledConnectivityManagerFeatures(): Long = 0

    /** O proxy da rede do processo: o Runtime não usa o que o Mac tiver. */
    override fun getProxyForNetwork(network: Network?): ProxyInfo? = null

    override fun requestNetwork(
        asUid: Int,
        networkCapabilities: NetworkCapabilities?,
        reqTypeInt: Int,
        messenger: Messenger,
        timeoutMs: Int,
        binder: IBinder?,
        legacyType: Int,
        callbackFlags: Int,
        callingPackageName: String?,
        callingAttributionTag: String?,
        declaredMethodsFlag: Int,
    ): NetworkRequest {
        val tipo = NetworkRequest.Type.entries[reqTypeInt]
        if (tipo != NetworkRequest.Type.TRACK_DEFAULT) {
            throw NaoAtendido.falha("android.net.IConnectivityManager", "requestNetwork(tipo $tipo)")
        }
        val padrao = NetworkCapabilities().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        return registrar(padrao, tipo, messenger)
    }

    override fun listenForNetwork(
        networkCapabilities: NetworkCapabilities,
        messenger: Messenger,
        binder: IBinder?,
        callbackFlags: Int,
        callingPackageName: String?,
        callingAttributionTag: String?,
        declaredMethodsFlag: Int,
    ): NetworkRequest = registrar(networkCapabilities, NetworkRequest.Type.LISTEN, messenger)

    override fun releaseNetworkRequest(networkRequest: NetworkRequest) {
        synchronized(ouvintes) { ouvintes.remove(networkRequest.requestId) }
    }

    private fun registrar(
        capacidades: NetworkCapabilities,
        tipo: NetworkRequest.Type,
        destino: Messenger,
    ): NetworkRequest {
        exigirPermissao()
        return synchronized(ouvintes) {
            val pedido = NetworkRequest(NetworkCapabilities(capacidades), ConnectivityManager.TYPE_NONE, ++pedidos, tipo)
            val ouvinte = Ouvinte(pedido, destino)
            ouvintes[pedido.requestId] = ouvinte
            avisar(ouvinte, Rede.esperar(0))
            pedido
        }
    }

    companion object {
        const val NOME = "connectivity"

        /** BLOCKED_REASON_NONE: nada impede o app de usar a rede. */
        private const val SEM_BLOQUEIO = 0

        /**
         * O que toda rede do Mac tem para o app, além do padrão do NetworkCapabilities. A validada é a
         * que o macOS diz ter uma rota de saída: o Runtime não faz a conexão de teste do Android.
         */
        private val CAPACIDADES =
            listOf(
                NetworkCapabilities.NET_CAPABILITY_INTERNET,
                NetworkCapabilities.NET_CAPABILITY_VALIDATED,
                NetworkCapabilities.NET_CAPABILITY_NOT_ROAMING,
                NetworkCapabilities.NET_CAPABILITY_NOT_CONGESTED,
                NetworkCapabilities.NET_CAPABILITY_NOT_SUSPENDED,
                NetworkCapabilities.NET_CAPABILITY_FOREGROUND,
                // O NetworkRequest.Builder a exige em todo pedido comum.
                NetworkCapabilities.NET_CAPABILITY_NOT_VCN_MANAGED,
            )
    }
}
