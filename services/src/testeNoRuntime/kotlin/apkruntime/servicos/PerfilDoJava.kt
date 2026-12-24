// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

/**
 * Onde uma thread gasta o tempo no Java: a pilha dela, lida a cada milissegundo por outra thread. Com o
 * interpretador, o `sample` do macOS só mostra o laço dele, e não os métodos.
 */
class PerfilDoJava(
    private val alvo: Thread,
) {
    private val noTopo = mutableMapOf<String, Int>()
    private val naPilha = mutableMapOf<String, Int>()
    private var leituras = 0

    @Volatile private var ligado = true

    private val leitora =
        Thread({
            while (ligado) {
                val pilha = alvo.stackTrace
                if (pilha.isNotEmpty() && pilha[0].methodName != "nativePollOnce") anotar(pilha)
                Thread.sleep(1)
            }
        }, "PerfilDoJava").apply { start() }

    private fun anotar(pilha: Array<StackTraceElement>) {
        leituras++
        val nomes = pilha.map { "${it.className}.${it.methodName}" }
        noTopo.merge(nomes[0], 1, Int::plus)
        for (nome in nomes.toSet()) naPilha.merge(nome, 1, Int::plus)
    }

    /** Para de ler e escreve os métodos que mais apareceram, no topo da pilha e em qualquer ponto dela. */
    fun terminar(etapa: String) {
        ligado = false
        leitora.join()
        for ((titulo, contagem) in listOf("no topo" to noTopo, "na pilha" to naPilha)) {
            println("perfil $etapa, $leituras leituras fora da espera, $titulo:")
            for ((nome, vezes) in contagem.entries.sortedByDescending { it.value }.take(MAIORES)) {
                println("perfil   %5.1f%%  %s".format(100.0 * vezes / leituras, nome))
            }
        }
    }

    private companion object {
        const val MAIORES = 45
    }
}
