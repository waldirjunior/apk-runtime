// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.Intent
import android.os.LocaleList
import android.os.SystemProperties
import kotlin.concurrent.thread

/**
 * Os idiomas que a pessoa prefere e o formato de hora que ela escolheu, da camada de hospedeiro do Runtime
 * (Degrau 5): os do Mac no app que o usuário abre, e inglês dos Estados Unidos, sem formato escolhido, nos
 * testes. Os nativos são da cola de JNI (glue/jni/idioma.cpp).
 */
object Idioma {
    init {
        System.loadLibrary("android_runtime")
    }

    /**
     * O formato de hora, com o valor dele em Settings.System.TIME_12_24, nulo quando ninguém escolheu e
     * vale o costume do idioma, e o das transmissões e do IApplicationThread.
     */
    enum class Hora(
        val numero: Int,
        val configuracao: String?,
        val preferencia: Int,
    ) {
        DO_IDIOMA(0, null, Intent.EXTRA_TIME_PREF_VALUE_USE_LOCALE_DEFAULT),
        DE_12(12, "12", Intent.EXTRA_TIME_PREF_VALUE_USE_12_HOUR),
        DE_24(24, "24", Intent.EXTRA_TIME_PREF_VALUE_USE_24_HOUR),
    }

    /** As preferências, com os [idiomas] na ordem e a região de cada um. */
    data class Preferencias(
        val idiomas: LocaleList,
        val hora: Hora,
    )

    private class Lidas(
        val versao: Long,
        val preferencias: Preferencias,
    )

    @Volatile
    private var lidas = esperar(0)

    val agora: Preferencias get() = lidas.preferencias

    /** Põe os idiomas onde o Android os guarda: na propriedade do sistema e no processo. */
    fun instalar() {
        guardar()
        LocaleList.setDefault(agora.idiomas)
    }

    /**
     * Passa a chamar [aoMudar] a cada mudança, com as preferências de antes e as de agora, até o fim do
     * processo.
     */
    fun acompanhar(aoMudar: (Preferencias, Preferencias) -> Unit) {
        thread(isDaemon = true, name = "Idioma") {
            while (true) {
                val antes = lidas
                lidas = esperar(antes.versao)
                guardar()
                aoMudar(antes.preferencias, agora)
            }
        }
    }

    private fun guardar() = SystemProperties.set("persist.sys.locale", agora.idiomas[0].toLanguageTag())

    private fun esperar(versao: Long): Lidas {
        val valores = LongArray(2)
        val idiomas = nativeEsperar(versao, valores)
        val (nova, hora) = valores
        return Lidas(nova, Preferencias(LocaleList.forLanguageTags(idiomas), Hora.entries.first { it.numero == hora.toInt() }))
    }

    /** Põe outras preferências no lugar das dos testes; os idiomas, como "pt-BR,en-US". */
    fun sintetizar(
        idiomas: String,
        hora: Hora = Hora.DO_IDIOMA,
    ) = check(nativeSintetizar(idiomas, hora.numero)) { "o processo tem o idioma do Mac" }

    @JvmStatic private external fun nativeEsperar(
        versao: Long,
        valores: LongArray,
    ): String

    @JvmStatic private external fun nativeSintetizar(
        idiomas: String,
        hora: Int,
    ): Boolean
}
