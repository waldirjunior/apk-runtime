// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hellojni

import android.content.res.AssetManager
import android.graphics.Bitmap
import com.facebook.soloader.SoLoader
import dalvik.annotation.optimization.CriticalNative
import dalvik.annotation.optimization.FastNative

/**
 * As funções de `libhello.so` e `libhello2.so` (`nativo/`), carregadas pelo SoLoader, que lê as
 * dependências da `libhello.so` e carrega antes a `libhello2.so` e a `libc++_shared.so`. As que
 * conferem algo do lado nativo devolvem "ok" ou o que falhou.
 */
object Nativo {
    init {
        SoLoader.loadLibrary("hello")
    }

    external fun saudacao(nome: String): String

    external fun dobro(numero: Long): Long

    external fun chamarJava(alvo: Chamado): String

    @Suppress("LongParameterList")
    external fun muitosArgumentos(
        a: Int,
        b: Long,
        c: String,
        d: Boolean,
        e: Byte,
        f: Short,
        g: Char,
        h: Int,
        i: Long,
        j: Float,
        k: Double,
        l: Boolean,
        m: Int,
        n: Double,
    ): String

    external fun registrada(numero: Int): Int

    /** Recebe a `JNIEnv`, como um método comum. */
    @FastNative
    @Suppress("LongParameterList")
    external fun rapida(
        texto: String,
        a: Int,
        b: Long,
        c: Double,
        d: Byte,
        e: Int,
        f: Short,
        g: Int,
        h: Boolean,
        i: Long,
    ): String

    /** Sem `JNIEnv` nem classe: os oito primeiros inteiros vão em registradores, e o resto, na pilha. */
    @JvmStatic
    @CriticalNative
    @Suppress("LongParameterList")
    external fun critica(
        a: Int,
        b: Long,
        c: Double,
        d: Int,
        e: Int,
        f: Int,
        g: Int,
        h: Int,
        i: Int,
        j: Byte,
        k: Short,
        l: Int,
        m: Long,
    ): Long

    @JvmStatic
    @CriticalNative
    external fun criticaRegistrada(
        a: Int,
        b: Double,
    ): Double

    external fun threads(): String

    external fun excecaoEntreBibliotecas(): String

    external fun arquivos(pasta: String): String

    external fun registroEFormatacao(): String

    external fun lerAsset(
        assets: AssetManager,
        nome: String,
    ): String

    external fun pintarBitmap(bitmap: Bitmap): String

    external fun ligacaoDinamica(): String

    external fun sistema(): String
}

/** O que o nativo chama no Java. */
class Chamado(
    private val prefixo: String,
) {
    @Suppress("LongParameterList")
    fun juntar(
        a: Int,
        b: Long,
        c: Float,
        d: Double,
        e: Boolean,
        f: Byte,
        g: Char,
        h: Short,
        i: String,
        j: Int,
        k: Double,
    ): String = "$prefixo $a $b $c $d $e $f $g $h $i $j $k"

    fun falhar(): Unit = throw IllegalStateException("falha pedida pelo nativo")

    companion object {
        @JvmStatic
        fun media(
            a: Double,
            b: Float,
            c: Int,
        ): Double = (a + b + c) / 3
    }
}
