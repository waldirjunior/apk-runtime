// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.res.Configuration
import android.graphics.Rect
import android.util.DisplayMetrics
import android.view.Display
import android.view.DisplayInfo
import android.view.Surface

/**
 * A tela do Runtime (Degrau B, B.6): o único display, de onde saem a configuração que o app recebe
 * e o DisplayInfo do gerente de telas. Com o hospedeiro de janela (Degrau 1, ADR 0014), é a área de
 * conteúdo da janela agora, com a densidade e a taxa de quadros da tela do sistema em que ela está;
 * sem ele (o dalvikvm dos Degraus 0 e B), um display fixo de 1080 x 1920 a 420 dpi e 60 Hz.
 */
object Tela {
    private val fixa = Hospedeiro.TelaDaJanela(1080, 1920, DisplayMetrics.DENSITY_420, 1_000_000_000L / 60)
    private val atual: Hospedeiro.TelaDaJanela get() = Hospedeiro.tela ?: fixa
    val larguraPx: Int get() = atual.larguraPx
    val alturaPx: Int get() = atual.alturaPx
    val densidadeDpi: Int get() = atual.densidadeDpi
    val escura: Boolean get() = atual.escura
    val taxaDeQuadros: Float get() = 1e9f / atual.periodoNs

    /** A área do display, em pixels. */
    fun limites(): Rect = Rect(0, 0, larguraPx, alturaPx)

    private fun emDp(px: Int): Int = px * DisplayMetrics.DENSITY_DEFAULT / densidadeDpi

    /** A configuração do display, como o system_server a entrega ao app. */
    fun configuracao(base: Configuration): Configuration =
        Configuration(base).apply {
            densityDpi = densidadeDpi
            // O modo noturno do app é a aparência do sistema hospedeiro.
            uiMode = Configuration.UI_MODE_TYPE_NORMAL or
                if (escura) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO
            if (Hospedeiro.tela != null) {
                touchscreen = Configuration.TOUCHSCREEN_FINGER
                keyboard = Configuration.KEYBOARD_QWERTY
                keyboardHidden = Configuration.KEYBOARDHIDDEN_NO
                hardKeyboardHidden = Configuration.HARDKEYBOARDHIDDEN_NO
            }
            screenWidthDp = emDp(larguraPx)
            screenHeightDp = emDp(alturaPx)
            smallestScreenWidthDp = minOf(screenWidthDp, screenHeightDp)
            screenLayout =
                Configuration.reduceScreenLayout(
                    Configuration.resetScreenLayout(base.screenLayout),
                    maxOf(screenWidthDp, screenHeightDp),
                    minOf(screenWidthDp, screenHeightDp),
                )
            orientation = if (larguraPx > alturaPx) Configuration.ORIENTATION_LANDSCAPE else Configuration.ORIENTATION_PORTRAIT
            val limites = limites()
            windowConfiguration.setBounds(limites)
            windowConfiguration.setAppBounds(limites)
            windowConfiguration.setMaxBounds(limites)
            windowConfiguration.setRotation(Surface.ROTATION_0)
        }

    /** O DisplayInfo do display padrão, ligado e sem recorte. */
    fun informacoes(): DisplayInfo =
        DisplayInfo().apply {
            displayId = Display.DEFAULT_DISPLAY
            layerStack = Display.DEFAULT_DISPLAY
            type = Display.TYPE_INTERNAL
            name = "APK Runtime"
            uniqueId = "apkruntime:0"
            // O toque não tem som nem vibração: o framework não os pede a serviço nenhum.
            flags = Display.FLAG_TOUCH_FEEDBACK_DISABLED
            appWidth = larguraPx
            appHeight = alturaPx
            logicalWidth = larguraPx
            logicalHeight = alturaPx
            smallestNominalAppWidth = minOf(larguraPx, alturaPx)
            smallestNominalAppHeight = minOf(larguraPx, alturaPx)
            largestNominalAppWidth = maxOf(larguraPx, alturaPx)
            largestNominalAppHeight = maxOf(larguraPx, alturaPx)
            rotation = Surface.ROTATION_0
            val modo = Display.Mode(1, larguraPx, alturaPx, taxaDeQuadros)
            modeId = modo.modeId
            defaultModeId = modo.modeId
            userPreferredModeId = modo.modeId
            supportedModes = arrayOf(modo)
            appsSupportedModes = arrayOf(modo)
            renderFrameRate = taxaDeQuadros
            logicalDensityDpi = densidadeDpi
            physicalXDpi = densidadeDpi.toFloat()
            physicalYDpi = densidadeDpi.toFloat()
            state = Display.STATE_ON
            committedState = Display.STATE_ON
            colorMode = Display.COLOR_MODE_DEFAULT
            supportedColorModes = intArrayOf(Display.COLOR_MODE_DEFAULT)
            brightnessMinimum = 0f
            brightnessMaximum = 1f
            brightnessDefault = 0.5f
        }
}
