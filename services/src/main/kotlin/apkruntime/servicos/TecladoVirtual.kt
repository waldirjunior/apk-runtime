// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.view.InputDevice
import android.view.KeyCharacterMap
import java.io.File

/**
 * O teclado virtual (Degrau B, B.6): o dispositivo de id -1 que o InputReader do Android sempre
 * cria, com o mapa de caracteres do Virtual.kcm do sistema, lido pela camada de hospedeiro. É por
 * ele que KeyCharacterMap.load(VIRTUAL_KEYBOARD) responde.
 */
object TecladoVirtual {
    const val MAPA = "/system/usr/keychars/Virtual.kcm"

    /** O mapa lido de [conteudo]; IllegalArgumentException com o arquivo e a linha, se recusado. */
    @JvmStatic
    external fun carregarMapa(
        nome: String,
        conteudo: ByteArray,
    ): KeyCharacterMap

    /** O dispositivo, como o InputReader descreve o teclado virtual. */
    fun dispositivo(): InputDevice =
        InputDevice
            .Builder()
            .setId(KeyCharacterMap.VIRTUAL_KEYBOARD)
            .setName("Virtual")
            .setDescriptor("virtual")
            .setSources(InputDevice.SOURCE_KEYBOARD)
            .setKeyboardType(InputDevice.KEYBOARD_TYPE_ALPHABETIC)
            .setKeyCharacterMap(carregarMapa(MAPA, File(MAPA).readBytes()))
            .build()
}
