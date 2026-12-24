// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.UserHandle
import apkruntime.servicos.gerado.IUserManagerNaoAtendido

/**
 * O gerente de usuários falso (serviço "user", Degrau B, B.6), no lugar do UserManagerService do
 * system_server. O Runtime tem um usuário só, o 0, sempre desbloqueado: os dados do app ficam numa
 * pasta da Instalação, sem o armazenamento cifrado por credencial que o Android libera ao
 * desbloquear o usuário. Os demais métodos falham com o nome, pela classe gerada.
 */
class ServicoDeUsuarios : IUserManagerNaoAtendido() {
    override fun isUserUnlockingOrUnlocked(userId: Int): Boolean = userId == UserHandle.USER_SYSTEM

    override fun isUserUnlocked(userId: Int): Boolean = userId == UserHandle.USER_SYSTEM

    companion object {
        const val NOME = "user"
    }
}
