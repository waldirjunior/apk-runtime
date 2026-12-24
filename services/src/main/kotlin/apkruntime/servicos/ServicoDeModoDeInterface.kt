// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.IUiModeManagerCallback
import android.app.UiModeManager
import android.app.UiModeManager.ContrastUtils
import android.content.res.Configuration
import apkruntime.servicos.gerado.IUiModeManagerNaoAtendido

/**
 * O gerente do modo de interface falso (serviço "uimode", Degrau 3), no lugar do
 * UiModeManagerService do system_server: o Runtime é um aparelho comum, nem carro, nem televisão, nem
 * relógio, com o contraste padrão e sem inversão de cores. O modo noturno é o da configuração, que vem
 * da aparência do sistema hospedeiro. Os demais métodos falham com o nome, pela classe gerada.
 */
class ServicoDeModoDeInterface(
    private val configuracao: () -> Configuration,
) : IUiModeManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    override fun getCurrentModeType(): Int = Configuration.UI_MODE_TYPE_NORMAL

    override fun getNightMode(): Int = if (configuracao().isNightModeActive) UiModeManager.MODE_NIGHT_YES else UiModeManager.MODE_NIGHT_NO

    /** Quem ouve o contraste e a inversão de cores: os dois são fixos, e ninguém é avisado. */
    override fun addCallback(callback: IUiModeManagerCallback) = Unit

    override fun getContrast(): Float = ContrastUtils.CONTRAST_DEFAULT_VALUE

    override fun getForceInvertState(): Int = UiModeManager.FORCE_INVERT_TYPE_OFF

    companion object {
        const val NOME = "uimode"
    }
}
