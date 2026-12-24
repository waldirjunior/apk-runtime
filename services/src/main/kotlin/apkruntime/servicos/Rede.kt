// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

/**
 * A rede do processo, da camada de hospedeiro do Runtime (Degrau 6, ADR 0042): a do Mac no app que o
 * usuário abre, e nenhuma, ou uma sintética, nos testes. É a mesma resposta que a libc de fachada usa
 * para deixar algo sair do computador. Os nativos são da cola de JNI (glue/jni/rede.cpp).
 */
object Rede {
    init {
        System.loadLibrary("android_runtime")
    }

    /** Por onde a rede passa, na ordem de HOST_TRANSPORTE_*. */
    enum class Transporte { WIFI, CELULAR, CABO }

    /**
     * A rede que há: o [numero] é um por conexão, e a mesma que passa a ser tarifada ou muda um endereço
     * o mantém. Os [enderecos] são os deste computador nela, como `192.0.2.7/24`.
     */
    data class Ligada(
        val numero: Int,
        val interfaceDoSistema: String,
        val transporte: Transporte,
        val tarifada: Boolean,
        val enderecos: List<String>,
    )

    /** A rede, ou nula, e a versão, que cresce a cada mudança e nunca é 0. */
    class Situacao(
        val versao: Long,
        val ligada: Ligada?,
    )

    val agora: Ligada?
        get() = esperar(0).ligada

    /** Espera, sem gastar CPU, a rede ser outra que a da [versao]. */
    fun esperar(versao: Long): Situacao {
        val valores = LongArray(QUANTOS_VALORES)
        val textos = nativeEsperar(versao, valores)?.split(' ')
        val (nova, numero, transporte, tarifada) = valores
        val ligada =
            textos?.let {
                Ligada(
                    numero.toInt(),
                    interfaceDoSistema = it.first(),
                    Transporte.entries[transporte.toInt()],
                    tarifada != 0L,
                    enderecos = it.drop(1).filter(String::isNotEmpty),
                )
            }
        return Situacao(nova, ligada)
    }

    /** O app não tem a permissão INTERNET: o processo fica sem sockets de internet até o fim. */
    fun negarInternet() = nativeNegarInternet()

    /** Derruba a rede dos testes, com as conexões dela, e este computador deixa de ser alcançado. */
    fun sintetizarQueda() = exigirADosTestes(nativeSintetizar(null, 0, false, ""))

    /**
     * Põe outra rede no lugar da dos testes. As conexões abertas continuam se o endereço delas ainda está
     * em [enderecos] e a rede é a mesma.
     */
    fun sintetizar(
        interfaceDoSistema: String,
        transporte: Transporte,
        tarifada: Boolean,
        enderecos: List<String> = DESTE_COMPUTADOR,
    ) = exigirADosTestes(nativeSintetizar(interfaceDoSistema, transporte.ordinal, tarifada, enderecos.joinToString(" ")))

    private fun exigirADosTestes(mudou: Boolean) = check(mudou) { "o processo não tem a rede dos testes" }

    private const val QUANTOS_VALORES = 4

    /** Os endereços do `lo0`, por onde passa a rede dos testes. */
    val DESTE_COMPUTADOR = listOf("127.0.0.1/8", "::1/128", "fe80::1/64")

    @JvmStatic private external fun nativeEsperar(
        versao: Long,
        valores: LongArray,
    ): String?

    @JvmStatic private external fun nativeSintetizar(
        interfaceDoSistema: String?,
        transporte: Int,
        tarifada: Boolean,
        enderecos: String,
    ): Boolean

    @JvmStatic private external fun nativeNegarInternet()
}
