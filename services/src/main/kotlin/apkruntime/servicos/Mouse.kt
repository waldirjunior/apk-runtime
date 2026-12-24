// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.view.InputDevice
import android.view.MotionEvent

/**
 * O mouse (Degrau 3, D3.5): o dispositivo de onde vêm as rolagens da roda e do trackpad do sistema
 * hospedeiro. Existe com o hospedeiro de janela. Os cliques são da [TelaDeToque].
 *
 * Os eixos da rolagem não têm alcance declarado: com ele, as listas do Android somam uma inércia
 * própria à rolagem de um mouse (DifferentialMotionFlingHelper), e a do trackpad já vem do sistema.
 */
object Mouse {
    /** O id que os MotionEvent do receptor de entrada levam (glue/jni/receptor_de_entrada.cpp). */
    const val ID = 2

    /** O dispositivo; a [geracao] muda com o alcance dos eixos da posição. */
    fun dispositivo(geracao: Int): InputDevice =
        InputDevice
            .Builder()
            .setId(ID)
            .setGeneration(geracao)
            .setName("Mouse do APK Runtime")
            .setDescriptor("apkruntime:mouse")
            .setSources(InputDevice.SOURCE_MOUSE)
            .addMotionRange(MotionEvent.AXIS_X, InputDevice.SOURCE_MOUSE, 0f, Tela.larguraPx - 1f, 0f, 0f, 0f)
            .addMotionRange(MotionEvent.AXIS_Y, InputDevice.SOURCE_MOUSE, 0f, Tela.alturaPx - 1f, 0f, 0f, 0f)
            .build()
}
