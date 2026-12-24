// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.view.InputDevice
import android.view.MotionEvent

/**
 * A tela de toque (Degrau 1, D1.6): o dispositivo de onde vêm os toques que o hospedeiro faz do
 * botão esquerdo do mouse, com um dedo só. Existe com o hospedeiro de janela.
 */
object TelaDeToque {
    /** O id que os MotionEvent do receptor de entrada levam (glue/jni/receptor_de_entrada.cpp). */
    const val ID = 1

    /** O dispositivo, com os eixos que os toques preenchem; a [geracao] muda com o alcance deles. */
    fun dispositivo(geracao: Int): InputDevice =
        InputDevice
            .Builder()
            .setId(ID)
            .setGeneration(geracao)
            .setName("Tela de toque do APK Runtime")
            .setDescriptor("apkruntime:toque")
            .setSources(InputDevice.SOURCE_TOUCHSCREEN)
            .addMotionRange(MotionEvent.AXIS_X, InputDevice.SOURCE_TOUCHSCREEN, 0f, Tela.larguraPx - 1f, 0f, 0f, 0f)
            .addMotionRange(MotionEvent.AXIS_Y, InputDevice.SOURCE_TOUCHSCREEN, 0f, Tela.alturaPx - 1f, 0f, 0f, 0f)
            .addMotionRange(MotionEvent.AXIS_PRESSURE, InputDevice.SOURCE_TOUCHSCREEN, 0f, 1f, 0f, 0f, 0f)
            .build()
}
