// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Choreographer
import java.io.File
import java.util.concurrent.CountDownLatch

/**
 * Quanto custa cada operação do Java no Runtime, para tests/desempenho-do-java/medir_custo_do_java.py,
 * que conta as instruções do processo de fora. Cada etapa imprime "inicio NOME", espera a leitura do
 * contador, repete a operação e imprime "fim NOME VEZES".
 *
 * Argumentos: o APK de um app que fica parado (hello-kotlin) e, para só ver em que métodos o tempo vai,
 * "perfil".
 */
object CustoDoJava {
    private const val MENSAGENS_NO_PERFIL = 200_000
    private const val QUADROS_MS = 5_000L

    /** O processo parado enquanto quem mede lê os contadores. */
    private const val LEITURA_MS = 200L
    private val principal by lazy { Handler(Looper.getMainLooper()) }

    interface Contador {
        fun mais(valor: Int): Int
    }

    class Somador : Contador {
        @JvmField var total = 0

        @JvmField var outro: Somador? = null

        override fun mais(valor: Int): Int = total + valor

        fun direto(valor: Int): Int = total + valor
    }

    private fun conta(vezes: Int): Int {
        var x = 1
        for (i in 0 until vezes) x = x * 31 + i
        return x
    }

    private fun campos(
        vezes: Int,
        alvo: Somador,
    ): Int {
        for (i in 0 until vezes) alvo.outro!!.total += i
        return alvo.total
    }

    private fun virtual(
        vezes: Int,
        alvo: Somador,
    ): Int {
        var x = 0
        for (i in 0 until vezes) x = alvo.direto(x)
        return x
    }

    private fun interfaces(
        vezes: Int,
        alvo: Contador,
    ): Int {
        var x = 0
        for (i in 0 until vezes) x = alvo.mais(x)
        return x
    }

    private fun vetor(
        vezes: Int,
        numeros: IntArray,
    ): Int {
        var x = 0
        for (i in 0 until vezes) x += numeros[i and 255]
        return x
    }

    private fun objetos(vezes: Int): Any {
        var x = Any()
        for (i in 0 until vezes) x = Any()
        return x
    }

    private fun jniCritica(vezes: Int): Long {
        var x = 0L
        for (i in 0 until vezes) x += SystemClock.uptimeMillis()
        return x
    }

    private fun jniRapida(
        vezes: Int,
        alvo: Any,
    ): Int {
        var x = 0
        for (i in 0 until vezes) x += System.identityHashCode(alvo)
        return x
    }

    private fun jniComum(vezes: Int): Long {
        var x = 0L
        for (i in 0 until vezes) x += Hospedeiro.quadrosEntregues()
        return x
    }

    private fun etapa(
        nome: String,
        vezes: Int,
        operacao: (Int) -> Unit,
    ) {
        operacao(vezes / 10)
        println("inicio $nome")
        SystemClock.sleep(LEITURA_MS)
        operacao(vezes)
        println("fim $nome $vezes")
        SystemClock.sleep(LEITURA_MS)
    }

    /** Uma mensagem por vez: a seguinte só entra na fila quando a anterior roda. */
    private fun mensagens(vezes: Int) {
        val fim = CountDownLatch(1)
        var faltam = vezes
        principal.post(
            object : Runnable {
                override fun run() {
                    if (--faltam > 0) principal.post(this) else fim.countDown()
                }
            },
        )
        fim.await()
    }

    /** Um callback vazio por quadro, repetido, como o que o React Native mantém. */
    private fun quadros(): Int {
        val fim = CountDownLatch(1)
        var contados = 0
        principal.post {
            val limite = SystemClock.uptimeMillis() + QUADROS_MS
            Choreographer.getInstance().postFrameCallback(
                object : Choreographer.FrameCallback {
                    override fun doFrame(instante: Long) {
                        contados++
                        if (SystemClock.uptimeMillis() < limite) {
                            Choreographer.getInstance().postFrameCallback(this)
                        } else {
                            fim.countDown()
                        }
                    }
                },
            )
        }
        fim.await()
        return contados
    }

    private fun perfis() {
        val interfaceDoApp = Looper.getMainLooper().thread
        PerfilDoJava(interfaceDoApp).apply { mensagens(MENSAGENS_NO_PERFIL) }.terminar("mensagem")
        PerfilDoJava(interfaceDoApp).apply { quadros() }.terminar("quadro")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            if (argumentos.size > 1) return@rodar perfis()
            val alvo = Somador().apply { outro = Somador() }
            val numeros = IntArray(256) { it }
            etapa("conta", 2_000_000) { conta(it) }
            etapa("campos", 1_000_000) { campos(it, alvo) }
            etapa("vetor", 1_000_000) { vetor(it, numeros) }
            etapa("virtual", 500_000) { virtual(it, alvo) }
            etapa("interface", 500_000) { interfaces(it, alvo) }
            etapa("objetos", 300_000) { objetos(it) }
            etapa("jni-critica", 300_000) { jniCritica(it) }
            etapa("jni-rapida", 300_000) { jniRapida(it, alvo) }
            etapa("jni-comum", 100_000) { jniComum(it) }
            mensagens(MENSAGENS_NO_PERFIL)
            etapa("mensagem", 20_000) { mensagens(it) }
            repeat(3) { quadros() }
            println("inicio parado")
            SystemClock.sleep(LEITURA_MS)
            SystemClock.sleep(QUADROS_MS)
            println("fim parado ${QUADROS_MS / 1000}")
            SystemClock.sleep(LEITURA_MS)
            println("inicio quadro")
            SystemClock.sleep(LEITURA_MS)
            println("fim quadro ${quadros()}")
            SystemClock.sleep(LEITURA_MS)
        }
    }
}
