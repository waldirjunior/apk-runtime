// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import apkruntime.servicos.gerado.IAudioServiceNaoAtendido

/**
 * O gerente de áudio falso (serviço "audio", Degrau 3), no lugar do AudioService do system_server. O
 * Runtime não toca som nesta entrega: os sons de toque ficam desligados, como num aparelho em que o
 * usuário os desligou. Os demais métodos falham com o nome, pela classe gerada.
 */
class ServicoDeAudio : IAudioServiceNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    /** O som de um toque: com os sons de toque desligados, o AudioService não faz nada. */
    override fun playSoundEffect(
        effectType: Int,
        userId: Int,
    ) = Unit

    companion object {
        const val NOME = "audio"
    }
}
