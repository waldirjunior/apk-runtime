// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import java.io.ByteArrayInputStream
import java.util.concurrent.atomic.AtomicInteger

/**
 * O documento que o app dá pronto (loadDataWithBaseURL): o motor navega a [endereco], e o provider
 * responde ele mesmo à requisição do documento, inclusive a de recarregar.
 *
 * Com uma base de rede ou de arquivo, a página é daquela origem. Sem base, ela é de uma origem opaca, como no Android:
 * o endereço é só do Runtime, a política de sandbox tira a origem dele, e o app vê [contado]. O endereço
 * data:, que daria o mesmo, é limitado a 2 MB pelo Chromium.
 */
internal class DadosEmMemoria private constructor(
    val endereco: String,
    /** O endereço que os retornos do WebViewClient dizem. */
    val contado: String,
    /** O endereço que getUrl diz: o do histórico. */
    val noHistorico: String,
    private val dados: ByteArray,
    private val tipo: String,
    private val opaca: Boolean,
) {
    private val canonico = enderecoCanonico(endereco)

    fun ehDe(outro: String) = enderecoCanonico(outro) == canonico

    val resposta
        get() =
            Resposta(
                status = 200,
                motivo = "OK",
                tipo = tipo,
                codificacao = Charsets.UTF_8.name(),
                cabecalhos = if (opaca) arrayOf("Content-Security-Policy", POLITICA) else emptyArray(),
            )

    fun corpo() = ByteArrayInputStream(dados)

    companion object {
        const val EM_BRANCO = "about:blank"
        private const val POLITICA = "sandbox allow-forms allow-modals allow-popups allow-scripts"
        private const val DOMINIO = "apkruntime-webview.invalid"
        private val proximo = AtomicInteger()

        fun criar(
            base: String?,
            dados: String,
            tipo: String?,
            historico: String?,
        ): DadosEmMemoria {
            val comOrigem = base != null && COM_ORIGEM.containsMatchIn(base)
            return DadosEmMemoria(
                endereco = if (comOrigem) base else "https://${proximo.incrementAndGet()}.$DOMINIO/",
                contado = base?.ifEmpty { null } ?: EM_BRANCO,
                noHistorico = historico?.ifEmpty { null } ?: EM_BRANCO,
                dados = dados.toByteArray(),
                tipo = tipo?.ifEmpty { null } ?: "text/html",
                opaca = !comOrigem,
            )
        }

        private val COM_ORIGEM = Regex("^(https?|file)://", RegexOption.IGNORE_CASE)
    }
}

/**
 * Os documentos que o app deu prontos a um WebView e aos quais o histórico dele ainda pode voltar. O motor
 * não diz qual entrada do histórico pede o documento, só o endereço: duas entradas do mesmo endereço, uma
 * dada pronta e outra não, são a mais nova delas.
 */
internal class DocumentosProntos {
    private val porEndereco =
        object : LinkedHashMap<String, DadosEmMemoria>() {
            override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, DadosEmMemoria>) = size > MAIOR_HISTORICO
        }

    @Synchronized
    fun guardar(documento: DadosEmMemoria) {
        esquecer(documento.endereco)
        porEndereco[enderecoCanonico(documento.endereco)] = documento
    }

    @Synchronized
    fun em(endereco: String): DadosEmMemoria? = porEndereco[enderecoCanonico(endereco)]

    /** O endereço passou a ser de um documento que não foi dado pronto. */
    @Synchronized
    fun esquecer(endereco: String) {
        porEndereco -= enderecoCanonico(endereco)
    }

    /** O histórico ficou só com estes. */
    @Synchronized
    fun manter(enderecos: List<String>) {
        porEndereco.keys.retainAll(enderecos.map(::enderecoCanonico).toSet())
    }

    private companion object {
        /** As entradas que o Chromium guarda no histórico de uma página. */
        const val MAIOR_HISTORICO = 50
    }
}
