// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import dalvik.system.PathClassLoader

/**
 * Carrega as bibliotecas nativas de um app instalado, na ordem dada, cada uma como o `System.load`
 * chamado por uma classe do app: pelo carregador de classes do APK, com o `JNI_OnLoad`. Imprime uma
 * linha antes e uma depois de cada, para que a última diga em qual o processo caiu, se cair.
 *
 * Argumentos: o pacote, uma classe do app e o que carregar. `libx.so` é o nome da biblioteca;
 * `Classe#metodo` é o método sem argumentos de um `object` do app, para a biblioteca cujo
 * `JNI_OnLoad` depende do estado que o código do app prepara antes de carregá-la.
 */
object CargaDeBibliotecas {
    @JvmStatic
    fun main(argumentos: Array<String>) {
        System.loadLibrary("android_runtime")
        val pasta = "/data/app/${argumentos[0]}"
        val carregador = PathClassLoader("$pasta/base.apk", "$pasta/lib/arm64", ClassLoader.getSystemClassLoader().parent)
        val classe = Class.forName(argumentos[1], false, carregador)
        val load0 =
            Runtime::class.java
                .getDeclaredMethod("load0", Class::class.java, String::class.java)
                .apply { isAccessible = true }
        for (alvo in argumentos.drop(2)) {
            println("carregando $alvo")
            val falha =
                runCatching {
                    if ('#' in alvo) {
                        val dono = Class.forName(alvo.substringBefore('#'), true, carregador)
                        dono.getMethod(alvo.substringAfter('#')).invoke(dono.getField("INSTANCE").get(null))
                    } else {
                        load0.invoke(Runtime.getRuntime(), classe, "$pasta/lib/arm64/$alvo")
                    }
                }.exceptionOrNull()
            println(if (falha == null) "ok $alvo" else "FALHA $alvo: ${falha.cause ?: falha}")
        }
    }
}
