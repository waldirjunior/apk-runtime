// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.text.format.DateFormat
import java.io.File
import java.text.SimpleDateFormat
import java.time.ZoneId
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import android.icu.util.TimeZone as FusoDoIcu

/**
 * O fuso horário do sistema hospedeiro (Degrau 5), dentro do Runtime, com o hello-kotlin: na abertura, e
 * quando ele muda com o app aberto, que recebe ACTION_TIMEZONE_CHANGED na mesma Activity. O fuso é
 * sintético, só deste processo.
 *
 * Argumentos: o APK da Instalação e, para abrir já em outro fuso, o nome dele.
 */
object TestesDoFuso {
    // 2026-12-22 e 2026-06-21, ao meio-dia em UTC: fora e dentro do horário de verão de Nova York.
    private val dezembro = Date(1_797_940_800_000)
    private val junho = Date(1_782_043_200_000)

    private fun conferir(
        contexto: Context,
        nome: String,
        horas: String,
    ) {
        val vistos = listOf(TimeZone.getDefault().id, ZoneId.systemDefault().id, FusoDoIcu.getDefault().id)
        check(vistos.all { it == nome }) { "fusos $vistos, esperava $nome" }
        val doJava = listOf(dezembro, junho).map { SimpleDateFormat("HH:mm", Locale.ROOT).format(it) }
        val doAndroid = listOf(dezembro, junho).map { DateFormat.format("HH:mm", it).toString() }
        check(doJava == doAndroid) { "$doJava no Java e $doAndroid no Android" }
        check(doJava.joinToString() == horas) { "$doJava em $nome, esperava $horas" }
        check(DateFormat.getTimeFormat(contexto).timeZone.id == nome)
        println("ok $nome: $horas")
    }

    private class Receptor : BroadcastReceiver() {
        val recebidos = mutableListOf<String?>()

        override fun onReceive(
            contexto: Context,
            intencao: Intent,
        ) {
            check(TimeZone.getDefault().id == intencao.getStringExtra(Intent.EXTRA_TIMEZONE)) { "o aviso chegou antes do fuso" }
            recebidos += intencao.getStringExtra(Intent.EXTRA_TIMEZONE)
        }
    }

    private fun AppEmTeste.mudar(
        receptor: Receptor,
        nome: String,
        horas: String,
    ) {
        val antes = atividade
        val avisos = receptor.recebidos.size
        Fuso.sintetizar(nome)
        esperar("o aviso de $nome") { receptor.recebidos.size > avisos }
        esperarParada(0)
        naPrincipal {
            check(receptor.recebidos.drop(avisos) == listOf(nome)) { "avisos ${receptor.recebidos}" }
            check(atividade === antes && !antes.isDestroyed) { "a Activity foi recriada" }
            conferir(atividade, nome, horas)
        }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val inicial = argumentos.getOrNull(1)
        inicial?.let(Fuso::sintetizar)
        AppEmTeste.rodar(File(argumentos[0])) {
            val receptor = Receptor()
            naPrincipal {
                conferir(atividade, inicial ?: "GMT", if (inicial == null) "12:00, 12:00" else "17:30, 17:30")
                atividade.registerReceiver(receptor, IntentFilter(Intent.ACTION_TIMEZONE_CHANGED))
            }
            mudar(receptor, "America/New_York", "07:00, 08:00")
            mudar(receptor, "America/Sao_Paulo", "09:00, 09:00")
        }
    }
}
