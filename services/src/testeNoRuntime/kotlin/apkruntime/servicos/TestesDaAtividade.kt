// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.ActivityThread
import android.app.IApplicationThread
import android.content.res.Configuration
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.system.Os
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.TextView
import java.io.File
import kotlin.system.exitProcess

/**
 * Teste da Activity do app (Degrau B, B.6), dentro do Runtime: o processo do app recebe a
 * Activity de entrada pelo gerente de tarefas, e, quando ela está retomada, ociosa e com o layout
 * feito, o teste confere a árvore de Views, o recurso de texto e a preferência gravada, imprime os
 * resultados e fica parado no Looper da thread principal até ler "encerrar" na entrada padrão,
 * quando sai com código 0. Recebe o APK da Instalação.
 */
object TestesDaAtividade {
    private class AtividadesDoTeste(
        apk: ApkLido,
        configuracao: Configuration,
        private val tarefas: ServicoDeTarefas,
    ) : ServicoDeAtividades(apk, configuracao, tarefas) {
        override fun attachApplication(
            app: IApplicationThread,
            startSeq: Long,
        ) {
            super.attachApplication(app, startSeq)
            // Roda a cada vez que a fila da thread principal esvazia, até a Activity ficar pronta.
            Looper.myQueue().addIdleHandler { !conferirSePronta(tarefas) }
            Handler(Looper.myLooper()!!).postDelayed({ desistir(tarefas) }, PRAZO_MS)
        }
    }

    private const val PACOTE = "apkruntime.hello"
    private const val PRAZO_MS = 30_000L
    private var pronta = false

    /** Sai com código 1 e o estado da Activity, se ela não ficou pronta no prazo. */
    private fun desistir(tarefas: ServicoDeTarefas) {
        if (pronta) return
        val ficha = tarefas.controlador.fichas().firstOrNull()
        val atividade = ficha?.let { ActivityThread.currentActivityThread().getActivity(it) }
        val decor = atividade?.window?.peekDecorView()
        System.err.println(
            "FALHA: a Activity não ficou pronta em ${PRAZO_MS / 1000} s: estado " +
                "${ficha?.let { tarefas.controlador.estado(it) }}, decorView " +
                "${decor?.let { "${it.width}x${it.height}, layout feito: ${it.isLaidOut}" }}",
        )
        exitProcess(1)
    }

    private fun conferirSePronta(tarefas: ServicoDeTarefas): Boolean {
        val ficha = tarefas.controlador.fichas().firstOrNull() ?: return false
        if (tarefas.controlador.estado(ficha) != ControladorDeAtividade.Estado.OCIOSA) return false
        val atividade = ActivityThread.currentActivityThread().getActivity(ficha) ?: return false
        if (!atividade.window.decorView.isLaidOut) return false
        pronta = true
        try {
            conferir(atividade)
        } catch (e: Throwable) {
            // A fila de mensagens engole a exceção de um tratador de ociosidade; o teste sai com ela.
            System.err.println("FALHA: $e")
            e.printStackTrace()
            exitProcess(1)
        }
        esperarEncerrar()
        return true
    }

    private fun descrever(
        atividade: Activity,
        vista: View,
    ): String {
        val id = atividade.resources.getResourceEntryName(vista.id)
        val texto = if (vista is EditText) "dica \"${vista.hint}\"" else "texto \"${(vista as TextView).text}\""
        val local = IntArray(2).also { vista.getLocationInWindow(it) }
        val dentro =
            vista.width > 0 &&
                vista.height > 0 &&
                local[0] >= 0 &&
                local[1] >= 0 &&
                local[0] + vista.width <= Tela.larguraPx &&
                local[1] + vista.height <= Tela.alturaPx
        check(dentro) { "$id fora do display: ${vista.width}x${vista.height} em ${local.toList()}" }
        return "${vista.javaClass.name} @id/$id, $texto, medida e posta no display"
    }

    private fun conferir(atividade: Activity) {
        println("ok Activity retomada e ociosa: ${atividade.javaClass.name}")
        // O momento em que a Activity fica pronta, para quem mede de fora (medir-b6.sh).
        System.out.flush()
        val conteudo = atividade.window.decorView.findViewById<ViewGroup>(android.R.id.content)
        val layout = conteudo.getChildAt(0) as ViewGroup
        println("ok layout: ${layout.javaClass.name} com ${layout.childCount} elementos")
        for (i in 0 until layout.childCount) {
            println("ok ${descrever(atividade, layout.getChildAt(i))}")
        }
        val saudacao = atividade.getString(atividade.resources.getIdentifier("saudacao", "string", PACOTE))
        val texto = layout.getChildAt(0) as TextView
        check(texto.text.toString() == saudacao) { "texto \"${texto.text}\", recurso \"$saudacao\"" }
        println("ok o texto vem do recurso string/saudacao do APK")
        val preferencias = File("/data/data/$PACOTE/shared_prefs/hello.xml")
        val estado = Os.stat(preferencias.path)
        check(estado.st_uid == Process.myUid() && estado.st_gid == Process.myUid()) { "dono ${estado.st_uid}:${estado.st_gid}" }
        println(
            "ok preferências em ${preferencias.path}: dono ${estado.st_uid}:${estado.st_gid}, modo " +
                Integer.toOctalString(estado.st_mode and 0x1ff),
        )
    }

    private fun esperarEncerrar() {
        val principal = Handler(Looper.getMainLooper())
        Thread {
            val linha = readlnOrNull()
            principal.post {
                println("ok encerrando a pedido do teste: $linha")
                exitProcess(if (linha == "encerrar") 0 else 1)
            }
        }.apply {
            isDaemon = true
            start()
        }
        println("ok parado no Looper da thread principal")
        System.out.flush()
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        ProcessoDoApp.preparar(File(argumentos[0]), ::AtividadesDoTeste)
        ProcessoDoApp.executar()
    }
}
