// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.database.ContentObserver
import android.icu.text.DecimalFormatSymbols
import android.icu.util.ULocale
import android.os.Handler
import android.os.LocaleList
import android.os.Looper
import android.provider.Settings
import android.text.format.DateFormat
import java.io.File
import java.text.NumberFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

/**
 * Os idiomas e o formato de hora do sistema hospedeiro (Degrau 5), dentro do Runtime, com o hello-kotlin,
 * que não declara locale em android:configChanges: na abertura, e quando mudam com o app aberto. O idioma
 * recria a Activity; o formato de hora, não. São sintéticos, só deste processo.
 *
 * Argumentos: o APK da Instalação e, para abrir já em português, qualquer outro.
 */
object TestesDoIdioma {
    /** 13h05 em GMT, o fuso dos testes. */
    private val hora = Date(1_797_944_700_000)

    /** Uma linha com tudo o que o app vê: idiomas, número, primeiro dia da semana e hora. */
    private fun visto(atividade: Activity): String {
        val idiomas = LocaleList.getDefault()
        for (contexto in listOf(atividade, atividade.application)) {
            val daConfiguracao = contexto.resources.configuration.locales
            check(daConfiguracao == idiomas) { "$daConfiguracao na configuração de $contexto e $idiomas no processo" }
        }
        check(Locale.getDefault() == idiomas[0] && ULocale.getDefault().toLocale() == idiomas[0]) {
            "${Locale.getDefault()} no Java, ${ULocale.getDefault()} no ICU e $idiomas no Android"
        }
        val numero = NumberFormat.getInstance().format(1234.5)
        check(numero == "%,.1f".format(1234.5) && DecimalFormatSymbols.getInstance().decimalSeparator in numero)
        val semana = Calendar.getInstance().firstDayOfWeek
        check(
            semana ==
                android.icu.util.Calendar
                    .getInstance()
                    .firstDayOfWeek,
        )
        val primeiroDia = if (semana == Calendar.MONDAY) "segunda" else "domingo".also { check(semana == Calendar.SUNDAY) }
        // O espaço antes de AM e PM não é o comum (U+202F).
        val horario = DateFormat.getTimeFormat(atividade).format(hora).replace('\u202f', ' ')
        check(DateFormat.is24HourFormat(atividade) == (horario == "13:05")) { horario }
        return "${idiomas.toLanguageTags()} | $numero | $primeiroDia | $horario"
    }

    private class Receptor : BroadcastReceiver() {
        val recebidos = mutableListOf<String>()

        override fun onReceive(
            contexto: Context,
            intencao: Intent,
        ) {
            val formato = intencao.getIntExtra(Intent.EXTRA_TIME_PREF_24_HOUR_FORMAT, -1)
            recebidos += checkNotNull(intencao.action).substringAfterLast('.') + if (formato < 0) "" else " $formato"
        }
    }

    private class Observador : ContentObserver(Handler(Looper.getMainLooper())) {
        var avisos = 0

        override fun onChange(selfChange: Boolean) {
            avisos++
        }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        if (argumentos.size > 1) Idioma.sintetizar("pt-BR,en-US")
        AppEmTeste.rodar(File(argumentos[0])) {
            val receptor = Receptor()
            val observador = naPrincipal { Observador() }
            naPrincipal {
                println("ok ${visto(atividade)}")
                val app = atividade.application
                val acoes = listOf(Intent.ACTION_LOCALE_CHANGED, Intent.ACTION_TIME_CHANGED)
                app.registerReceiver(receptor, IntentFilter().apply { acoes.forEach(::addAction) })
                app.contentResolver.registerContentObserver(
                    Settings.System.getUriFor(Settings.System.TIME_12_24),
                    false,
                    observador,
                )
            }

            fun mudar(
                idiomas: String,
                hora: Idioma.Hora,
                recria: Boolean,
            ) {
                val antes = atividade
                receptor.recebidos.clear()
                observador.avisos = 0
                Idioma.sintetizar(idiomas, hora)
                esperar("o aviso de $idiomas, $hora") { receptor.recebidos.isNotEmpty() }
                if (recria) esperar("a Activity recriada") { atividade !== antes && atividade.window.decorView.isLaidOut }
                esperarParada(0)
                naPrincipal {
                    check((atividade !== antes) == recria) { "a Activity foi recriada: ${atividade !== antes}" }
                    println("ok ${visto(atividade)} | ${receptor.recebidos.joinToString()} | ${observador.avisos}")
                }
            }
            mudar("de-DE-u-fw-sun,pt-BR", Idioma.Hora.DO_IDIOMA, recria = true)
            mudar("de-DE-u-fw-sun,pt-BR", Idioma.Hora.DE_12, recria = false)
            mudar("en-US-u-fw-mon", Idioma.Hora.DE_24, recria = true)
            mudar("en-US-u-fw-mon", Idioma.Hora.DO_IDIOMA, recria = false)
        }
    }
}
