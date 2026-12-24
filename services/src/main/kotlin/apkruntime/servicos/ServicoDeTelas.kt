// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.ColorSpace
import android.hardware.OverlayProperties
import android.hardware.display.DisplayManagerGlobal
import android.hardware.display.IDisplayManagerCallback
import android.view.Display
import android.view.DisplayInfo
import apkruntime.servicos.gerado.IDisplayManagerNaoAtendido

/**
 * O gerente de telas falso (serviço "display", Degrau B, B.6), no lugar do DisplayManagerService do
 * system_server: um display só, o padrão, com o tamanho e a densidade de [Tela]. Os demais métodos
 * falham com o nome, pela classe gerada.
 */
class ServicoDeTelas : IDisplayManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    override fun getDisplayInfo(displayId: Int): DisplayInfo? = if (displayId == Tela.informacoes().displayId) Tela.informacoes() else null

    override fun getDisplayIds(includeDisabled: Boolean): IntArray = intArrayOf(Tela.informacoes().displayId)

    /** O Runtime desenha em sRGB na CPU: o espaço de cor amplo preferido é o próprio sRGB. */
    override fun getPreferredWideGamutColorSpaceId(): Int = ColorSpace.Named.SRGB.ordinal

    /**
     * O que o compositor mostra sem converter: as propriedades padrão do AOSP (RGBA 8888 em sRGB),
     * as do compositor do Runtime (ADR 0013).
     */
    override fun getOverlaySupport(): OverlayProperties = OverlayProperties.getDefault()

    private val ouvintes = mutableListOf<Pair<IDisplayManagerCallback, Long>>()

    /** Quem ouve os eventos dos displays. */
    @Synchronized
    fun ouvintes(): List<Pair<IDisplayManagerCallback, Long>> = ouvintes.toList()

    @Synchronized
    override fun registerCallbackWithEventMask(
        callback: IDisplayManagerCallback,
        eventsMask: Long,
    ) {
        ouvintes.removeAll { it.first.asBinder() == callback.asBinder() }
        ouvintes += callback to eventsMask
    }

    /** Avisa quem ouve que o display mudou: a janela tem outro tamanho ou outra escala. */
    fun avisarMudanca() {
        for ((ouvinte, eventos) in ouvintes()) {
            if (eventos and DisplayManagerGlobal.INTERNAL_EVENT_FLAG_DISPLAY_BASIC_CHANGED != 0L) {
                ouvinte.onDisplayEvent(Display.DEFAULT_DISPLAY, DisplayManagerGlobal.EVENT_DISPLAY_BASIC_CHANGED)
            }
        }
    }

    companion object {
        const val NOME = "display"
    }
}
