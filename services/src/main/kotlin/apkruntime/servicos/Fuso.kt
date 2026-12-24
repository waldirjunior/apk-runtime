// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.SystemProperties
import dalvik.system.RuntimeHooks
import kotlin.concurrent.thread

/**
 * O fuso horário do processo, da camada de hospedeiro do Runtime (Degrau 5): o do Mac no app que o
 * usuário abre, e um sintético nos testes. É o mesmo que a libc das bibliotecas do app usa. Os nativos
 * são da cola de JNI (glue/jni/fuso.cpp).
 */
object Fuso {
    init {
        System.loadLibrary("android_runtime")
    }

    /**
     * Põe o fuso na propriedade em que o Android o guarda e, como o RuntimeInit, faz o TimeZone lê-lo
     * dela. Passa a chamar [aoMudar] a cada mudança, com a propriedade já trocada, até o fim do processo.
     */
    fun acompanhar(aoMudar: (String) -> Unit) {
        var versao = guardar(0).first
        RuntimeHooks.setTimeZoneIdSupplier { SystemProperties.get(PROPRIEDADE) }
        thread(isDaemon = true, name = "Fuso") {
            while (true) {
                val (nova, nome) = guardar(versao)
                versao = nova
                aoMudar(nome)
            }
        }
    }

    /** Espera o fuso ser outro que o da [versao] e o põe na propriedade. */
    private fun guardar(versao: Long): Pair<Long, String> {
        val nova = LongArray(1)
        val nome = nativeEsperar(versao, nova)
        SystemProperties.set(PROPRIEDADE, nome)
        return nova[0] to nome
    }

    /** Põe outro fuso no lugar do dos testes, pelo nome na base da IANA. */
    fun sintetizar(nome: String) = check(nativeSintetizar(nome)) { "$nome não existe, ou o processo tem o fuso do Mac" }

    private const val PROPRIEDADE = "persist.sys.timezone"

    @JvmStatic private external fun nativeEsperar(
        versao: Long,
        nova: LongArray,
    ): String

    @JvmStatic private external fun nativeSintetizar(nome: String): Boolean
}
