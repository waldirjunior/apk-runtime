// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.pm.ResolveInfo

/**
 * O navegador do Mac, que o app vê como o navegador de um aparelho: outro app, com uma Activity que
 * abre endereços http e https (ADR 0031). Endereço com usuário ou senha não é dele, e uma intenção que
 * pede um app que não seja navegador também não. Endereço deste Mac ou da rede local, a camada de
 * hospedeiro recusa.
 */
object NavegadorDoMac {
    const val PACOTE = "apkruntime.navegador"

    private val filtro =
        IntentFilter(Intent.ACTION_VIEW).apply {
            addCategory(Intent.CATEGORY_DEFAULT)
            addCategory(Intent.CATEGORY_BROWSABLE)
            addDataScheme("http")
            addDataScheme("https")
        }

    /** O que a camada de hospedeiro fez com um endereço, com os valores de HOST_RECUSA_*. */
    enum class Abertura { ABERTO, ENDERECO_RECUSADO, FORA_DA_FRENTE, SEM_ACAO_DO_USUARIO, SEM_NAVEGADOR }

    /** A Activity do navegador, se é ela que atende a intenção, ou nula. */
    fun resolver(
        intencao: Intent,
        tipo: String?,
    ): ResolveInfo? {
        val outroApp = intencao.component != null || intencao.`package`.let { it != null && it != PACOTE }
        val semNavegador = intencao.flags and Intent.FLAG_ACTIVITY_REQUIRE_NON_BROWSER != 0
        if (outroApp || semNavegador || intencao.selector != null || intencao.data?.userInfo != null) return null
        val grau = filtro.match(intencao.action, tipo, intencao.scheme, intencao.data, intencao.categories, PACOTE)
        if (grau < 0) return null
        return ResolveInfo().apply {
            filter = filtro
            match = grau
            isDefault = true
            activityInfo =
                ActivityInfo().apply {
                    packageName = PACOTE
                    name = "$PACOTE.Navegador"
                    exported = true
                    applicationInfo = ApplicationInfo().also { it.packageName = PACOTE }
                }
        }
    }
}
