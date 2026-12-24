// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import java.io.IOException
import java.io.InputStream

/** Uma requisição da página, como o motor a conta. */
internal class Pedido(
    val endereco: String,
    val metodo: String,
    val cabecalhos: Map<String, String>,
    val principal: Boolean,
    val gesto: Boolean,
) {
    companion object {
        /** Dos textos do evento: o endereço, o método e os cabeçalhos, nome e valor. */
        fun ler(
            textos: Array<String>,
            principal: Boolean,
            gesto: Boolean,
        ) = Pedido(textos[0], textos[1], textos.drop(2).chunked(2).associate { (nome, valor) -> nome to valor }, principal, gesto)
    }

    /** O mesmo pedido como o app o fez: o motor só busca o endereço, e nada disto vai à rede. */
    fun comoPedido(carga: Carga) = Pedido(endereco, carga.metodo, cabecalhos + carga.cabecalhos, principal, gesto)
}

/** Uma carga que o app pediu com método ou cabeçalhos próprios. */
internal class Carga(
    endereco: String,
    val metodo: String,
    val cabecalhos: Map<String, String>,
) {
    private val canonico = enderecoCanonico(endereco)

    fun ehDe(pedido: Pedido) = pedido.principal && enderecoCanonico(pedido.endereco) == canonico
}

/** O começo da resposta do app: o corpo vem depois. */
internal class Resposta(
    val status: Int,
    val motivo: String,
    val tipo: String,
    val codificacao: String,
    val cabecalhos: Array<String>,
) {
    companion object {
        private const val OK = 200
        private const val NAO_ENCONTRADO = 404

        /**
         * Da resposta que o app montou, com o que ela pode não dizer. Sem status, como no construtor
         * antigo de WebResourceResponse, o corpo diz se o recurso existe.
         */
        fun converter(
            status: Int,
            motivo: String?,
            tipo: String?,
            codificacao: String?,
            cabecalhos: Map<String, String>?,
            temCorpo: Boolean,
        ) = Resposta(
            status =
                if (status != 0) {
                    status
                } else if (temCorpo) {
                    OK
                } else {
                    NAO_ENCONTRADO
                },
            motivo = motivo.orEmpty(),
            tipo = tipo.orEmpty(),
            codificacao = codificacao.orEmpty(),
            cabecalhos = cabecalhos.orEmpty().flatMap { (nome, valor) -> listOf(nome, valor) }.toTypedArray(),
        )
    }
}

private const val PARTE = 64 * 1024

/**
 * Entrega o corpo em partes a [destino], que devolve falso quando a página desiste da requisição, e fecha
 * o corpo. Devolve o erro de leitura, se houve.
 */
internal fun entregarCorpo(
    corpo: InputStream?,
    destino: (ByteArray, Int) -> Boolean,
): IOException? =
    try {
        corpo?.use {
            val parte = ByteArray(PARTE)
            while (true) {
                val lidos = it.read(parte)
                if (lidos < 0 || (lidos > 0 && !destino(parte, lidos))) break
            }
        }
        null
    } catch (erro: IOException) {
        erro
    }

private val PARTES_DO_ENDERECO = Regex("^([A-Za-z][A-Za-z0-9+.-]*)://([^/?#]*)([^#]*)")
private val PORTAS_PADRAO = mapOf("http" to ":80", "https" to ":443")

/**
 * O endereço como o motor o escreve ao pedir: esquema e hospedeiro em minúsculas, sem a porta padrão,
 * com o caminho e sem o fragmento.
 */
internal fun enderecoCanonico(endereco: String): String {
    val (esquema, autoridade, resto) = PARTES_DO_ENDERECO.find(endereco.trim())?.destructured ?: return endereco
    val minusculo = esquema.lowercase()
    val hospedeiro = autoridade.lowercase().removeSuffix(PORTAS_PADRAO[minusculo] ?: "")
    return "$minusculo://$hospedeiro" + if (resto.startsWith("/")) resto else "/$resto"
}
