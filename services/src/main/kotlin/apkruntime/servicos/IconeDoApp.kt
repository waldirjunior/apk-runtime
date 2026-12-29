// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Path
import android.graphics.drawable.AdaptiveIconDrawable
import android.graphics.drawable.Drawable
import java.io.File
import kotlin.concurrent.thread
import kotlin.math.roundToInt

/**
 * Desenha o ícone de um APK para o Lançador dele (ADR 0027), pelo próprio framework: vale para
 * imagem, vetor e ícone adaptável. Não carrega código do app. Grava um PNG por lado pedido, na forma
 * dos ícones do macOS: o desenho num quadrado de cantos redondos, com margem.
 *
 *   IconeDoApp APK PASTA LADO...
 *
 * O desenho é de quem fez o APK e pode não terminar. Com a propriedade apkruntime.termina_com_a_entrada, a VM
 * acaba quando a entrada padrão fecha, o que acontece também se quem pediu o ícone for morto.
 */
object IconeDoApp {
    /** A grade de ícones do macOS: num ícone de 1024, o corpo tem 824, com cantos de 185. */
    private const val CORPO = 824f / 1024
    private const val CANTO = 185f / 1024

    /** As camadas de um ícone adaptável têm 108 dp, e a máscara mostra os 72 do meio. */
    private const val CAMADA_SOBRE_A_MASCARA = 108f / 72

    @JvmStatic
    fun main(argumentos: Array<String>) {
        require(argumentos.size >= 3) { "uso: IconeDoApp APK PASTA LADO..." }
        if (System.getProperty("apkruntime.termina_com_a_entrada") != null) {
            thread(isDaemon = true) {
                while (System.`in`.read() >= 0) Unit
                Runtime.getRuntime().halt(1)
            }
        }
        // O analisador de pacotes do framework pede o serviço de permissões ao ler o manifesto.
        val permissoes = File(RecursosDoSistema.instalar().parentFile.parentFile, "etc/permissions/platform.xml")
        RegistroDeServicos.instalar().registrar(ServicoDePermissoes.NOME, ServicoDePermissoes(permissoes))
        val apk = LeitorDeApk.ler(File(argumentos[0]))
        for (lado in argumentos.drop(2).map(String::toInt)) {
            val imagem = desenhar(icone(apk, lado), lado)
            File(argumentos[1], "$lado.png").outputStream().use { saida ->
                check(imagem.compress(Bitmap.CompressFormat.PNG, 100, saida)) { "o PNG de $lado não foi gravado" }
            }
        }
    }

    /** O ícone na maior densidade que o lado pede, ou o padrão do Android, se o APK não tem ícone. */
    private fun icone(
        apk: ApkLido,
        lado: Int,
    ): Drawable {
        val densidade = lado * DENSIDADE_PADRAO / ICONE_EM_DP
        val id = apk.aplicacao.icon
        return if (id != 0) {
            apk.recursos.getDrawableForDensity(id, densidade, null)
        } else {
            apk.recursos.getDrawable(android.R.drawable.sym_def_app_icon, null)
        }.let(::checkNotNull)
    }

    private const val DENSIDADE_PADRAO = 160
    private const val ICONE_EM_DP = 48

    internal fun desenhar(
        icone: Drawable,
        lado: Int,
    ): Bitmap {
        val imagem = Bitmap.createBitmap(lado, lado, Bitmap.Config.ARGB_8888)
        val tela = Canvas(imagem)
        val margem = lado * (1 - CORPO) / 2
        val corpo = lado * CORPO
        if (icone is AdaptiveIconDrawable) {
            val mascara = Path()
            val raio = lado * CANTO
            mascara.addRoundRect(margem, margem, margem + corpo, margem + corpo, raio, raio, Path.Direction.CW)
            tela.clipPath(mascara)
            val sobra = corpo * (CAMADA_SOBRE_A_MASCARA - 1) / 2
            for (camada in listOfNotNull(icone.background, icone.foreground)) {
                desenharEm(tela, camada, margem - sobra, corpo + 2 * sobra)
            }
        } else {
            desenharEm(tela, icone, margem, corpo)
        }
        return imagem
    }

    private fun desenharEm(
        tela: Canvas,
        desenho: Drawable,
        canto: Float,
        lado: Float,
    ) {
        val fim = (canto + lado).roundToInt()
        desenho.setBounds(canto.roundToInt(), canto.roundToInt(), fim, fim)
        desenho.draw(tela)
    }
}
