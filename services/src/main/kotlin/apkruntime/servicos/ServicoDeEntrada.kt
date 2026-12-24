// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.hardware.input.IInputDevicesChangedListener
import android.os.IBinder
import android.view.InputDevice
import android.view.PointerIcon
import apkruntime.servicos.gerado.IInputManagerNaoAtendido

/**
 * O gerente de entrada falso (serviço "input", Degrau B, B.6), no lugar do InputManagerService do
 * system_server. Tem o [TecladoVirtual] e, com o hospedeiro de janela, a [TelaDeToque] (Degrau 1,
 * D1.6) e o [Mouse] (Degrau 3, D3.5). Os eventos não passam por ele: o receptor da janela os recebe do hospedeiro. Os demais
 * dispositivos e métodos falham com o nome, pela classe gerada.
 */
class ServicoDeEntrada : IInputManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    private val teclado: InputDevice by lazy { TecladoVirtual.dispositivo() }
    private var geracaoDaTela = 0
    private val ouvintes = mutableListOf<IInputDevicesChangedListener>()

    /**
     * A estratégia do VelocityTracker que o InputManagerService lê do DeviceConfig do aparelho; sem
     * ajuste, nula, e o VelocityTracker usa a padrão. O Runtime não tem ajuste.
     */
    override fun getVelocityTrackerStrategy(): String? = null

    @Synchronized
    private fun dispositivos(): List<InputDevice> =
        if (Hospedeiro.tela == null) {
            listOf(teclado)
        } else {
            listOf(teclado, TelaDeToque.dispositivo(geracaoDaTela), Mouse.dispositivo(geracaoDaTela))
        }

    override fun getInputDeviceIds(): IntArray = dispositivos().map { it.id }.toIntArray()

    override fun getInputDevice(deviceId: Int): InputDevice =
        requireNotNull(dispositivos().find { it.id == deviceId }) {
            "IInputManager.getInputDevice: o dispositivo $deviceId não existe no Runtime"
        }

    @Synchronized
    override fun registerInputDevicesChangedListener(listener: IInputDevicesChangedListener) {
        ouvintes += listener
    }

    /** A tela de toque e o mouse acompanham a janela, que mudou: os eixos deles têm outro alcance. */
    @Synchronized
    fun telaMudou() {
        geracaoDaTela++
        val geracoes = dispositivos().flatMap { listOf(it.id, it.generation) }.toIntArray()
        ouvintes.forEach { it.onInputDevicesChanged(geracoes) }
    }

    /**
     * O desenho do ponteiro que a View sob ele pede. O ponteiro é o do sistema hospedeiro, que continua
     * a ser a seta: o pedido volta recusado.
     */
    override fun setPointerIcon(
        icon: PointerIcon,
        displayId: Int,
        deviceId: Int,
        pointerId: Int,
        inputToken: IBinder?,
    ): Boolean = false

    companion object {
        const val NOME = "input"
    }
}
