// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hellorede

import android.app.Activity
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Bundle
import android.util.Log
import android.widget.TextView
import java.io.File
import java.util.Properties
import kotlin.concurrent.thread

/**
 * A Activity do app de rede (Degrau 6, D6.1 e D6.2): fala com o servidor de teste cujas portas estão
 * em files/servidor.properties, mostra uma linha por prova e emite um marcador de log para cada uma
 * ("<prova>: <resultado>"). Em cima, o que o app sabe da rede, com uma linha por aviso.
 */
class MainActivity : Activity() {
    private val avisos =
        object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(rede: Network) = anotar("rede disponível")

            override fun onCapabilitiesChanged(
                rede: Network,
                capacidades: NetworkCapabilities,
            ) {
                val porOnde = if (capacidades.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) "Wi-Fi" else "outra"
                val livre = capacidades.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
                anotar("rede por $porOnde, ${if (livre) "livre" else "tarifada"}")
            }

            override fun onLost(rede: Network) = anotar("rede perdida")
        }

    private var provas: Provas? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(avisos)
        val servidor = Properties().apply { File(filesDir, "servidor.properties").inputStream().use(::load) }
        val provas = Provas(servidor, aoPerder = { mostrar(R.id.resultado, it) }).also { provas = it }
        thread(name = "provas") {
            for ((nome, provar) in provas.todas) {
                val resultado = runCatching(provar).getOrElse { "FALHOU: $it, por ${it.cause}" }
                Log.i(TAG, "$nome: $resultado")
                mostrar(R.id.resultado, "$nome: $resultado")
            }
            Log.i(TAG, "fim")
            mostrar(R.id.resultado, "fim")
        }
    }

    override fun onDestroy() {
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(avisos)
        provas?.fechar()
        super.onDestroy()
    }

    private fun anotar(aviso: String) {
        Log.i(TAG, aviso)
        mostrar(R.id.conectividade, aviso)
    }

    private fun mostrar(
        onde: Int,
        linha: String,
    ) = runOnUiThread { findViewById<TextView>(onde).append("$linha\n") }

    private companion object {
        const val TAG = "HelloRede"
    }
}
