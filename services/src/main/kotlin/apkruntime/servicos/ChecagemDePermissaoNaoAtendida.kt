// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.AttributionSource
import android.os.PermissionEnforcer

/**
 * O PermissionEnforcer dos serviços falsos. O Stub de um serviço com @EnforcePermission recebe um, e
 * o padrão pede o Context do sistema, que o processo do app não tem; o do Runtime falha com o nome se
 * um método o chamar. Nenhum método atendido pelos serviços falsos checa permissão.
 */
object ChecagemDePermissaoNaoAtendida : PermissionEnforcer() {
    private const val SERVICO = "android.os.PermissionEnforcer"

    override fun checkPermission(
        permission: String,
        source: AttributionSource,
    ): Int = throw NaoAtendido.falha(SERVICO, "checkPermission")

    override fun checkPermission(
        permission: String,
        pid: Int,
        uid: Int,
    ): Int = throw NaoAtendido.falha(SERVICO, "checkPermission")
}
