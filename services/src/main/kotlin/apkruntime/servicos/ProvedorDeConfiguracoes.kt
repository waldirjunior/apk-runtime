// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.net.Uri
import android.os.Bundle
import android.provider.Settings

/**
 * O provedor das configurações do sistema (autoridade "settings", Degrau B, B.6), no lugar do
 * SettingsProvider do system_server. A única configuração que o Runtime tem é o formato de hora que a
 * pessoa escolheu ([Idioma]). A leitura de qualquer outra, global, segura, do sistema ou de flag do
 * DeviceConfig, responde que ela não está definida, e quem lê usa o próprio valor padrão, como num
 * aparelho em que ela nunca foi gravada.
 * Gravar e as demais operações falham com o nome.
 */
class ProvedorDeConfiguracoes : ContentProvider() {
    override fun onCreate(): Boolean = true

    override fun call(
        method: String,
        arg: String?,
        extras: Bundle?,
    ): Bundle? =
        when (method) {
            in LEITURAS -> {
                val hora = method == Settings.CALL_METHOD_GET_SYSTEM && arg == Settings.System.TIME_12_24
                Bundle().apply {
                    putString(Settings.NameValueTable.VALUE, if (hora) Idioma.agora.hora.configuracao else null)
                }
            }

            // As flags do DeviceConfig de um espaço de nomes: nenhuma gravada.
            LISTA_DE_FLAGS -> {
                Bundle().apply { putSerializable(Settings.NameValueTable.VALUE, HashMap<String, String>()) }
            }

            else -> {
                throw NaoAtendido.falha(SERVICO, method)
            }
        }

    override fun query(
        uri: Uri,
        projection: Array<out String>?,
        selection: String?,
        selectionArgs: Array<out String>?,
        sortOrder: String?,
    ): Cursor = throw NaoAtendido.falha(SERVICO, "query")

    override fun getType(uri: Uri): String = throw NaoAtendido.falha(SERVICO, "getType")

    override fun insert(
        uri: Uri,
        values: ContentValues?,
    ): Uri = throw NaoAtendido.falha(SERVICO, "insert")

    override fun delete(
        uri: Uri,
        selection: String?,
        selectionArgs: Array<out String>?,
    ): Int = throw NaoAtendido.falha(SERVICO, "delete")

    override fun update(
        uri: Uri,
        values: ContentValues?,
        selection: String?,
        selectionArgs: Array<out String>?,
    ): Int = throw NaoAtendido.falha(SERVICO, "update")

    companion object {
        private const val SERVICO = "provedor settings"

        /** Os métodos de leitura de uma configuração, os de Settings.CALL_METHOD_GET_*. */
        private val LEITURAS = setOf("GET_global", "GET_secure", "GET_system", "GET_config")
        private const val LISTA_DE_FLAGS = "LIST_config"
    }
}
