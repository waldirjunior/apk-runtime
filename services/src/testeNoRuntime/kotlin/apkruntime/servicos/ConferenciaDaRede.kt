// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import java.net.URL
import java.security.cert.X509Certificate
import javax.net.ssl.HttpsURLConnection

/**
 * A conferência manual da rede do Mac (docs/roadmap/degrau-6-conferencia-manual-da-rede.md): pede o
 * endereço dado, com as autoridades certificadoras do Mac, e pede de novo a cada mudança da rede, até ser
 * interrompido. Só para quem confere: nenhum teste automático a roda, porque ela sai para a internet.
 */
object ConferenciaDaRede {
    private const val PRAZO_MS = 10_000

    @JvmStatic
    fun main(argumentos: Array<String>) {
        var versao = 0L
        while (true) {
            val situacao = Rede.esperar(versao)
            versao = situacao.versao
            val rede = situacao.ligada?.let { "${it.transporte}, ${it.interfaceDoSistema}${if (it.tarifada) ", tarifada" else ""}" }
            println("rede: ${rede ?: "nenhuma"}")
            println("${argumentos[0]}: ${runCatching { pedir(argumentos[0]) }.getOrElse { it }}")
        }
    }

    private fun pedir(endereco: String): String {
        val conexao = URL(endereco).openConnection() as HttpsURLConnection
        try {
            conexao.connectTimeout = PRAZO_MS
            conexao.readTimeout = PRAZO_MS
            val codigo = conexao.responseCode
            val raiz = conexao.serverCertificates.last() as X509Certificate
            return "$codigo, por ${conexao.cipherSuite}, cadeia até ${raiz.issuerX500Principal.name}"
        } finally {
            conexao.disconnect()
        }
    }
}
