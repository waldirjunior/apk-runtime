// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.pm.ParceledListSlice
import android.provider.Settings
import android.service.notification.StatusBarNotification
import apkruntime.servicos.gerado.INotificationManagerNaoAtendido

/**
 * O gerente de notificações falso (serviço "notification", Degrau 5), no lugar do
 * NotificationManagerService do system_server. As notificações estão desligadas para o app, como num
 * aparelho em que o usuário não as permitiu: o app pergunta e recebe que não pode, e os canais que
 * ele cria ficam guardados enquanto o processo vive. Publicar uma notificação e os demais métodos
 * falham com o nome, pela classe gerada.
 */
class ServicoDeNotificacoes(
    private val pacote: String,
) : INotificationManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    private val canais = linkedMapOf<String, NotificationChannel>()
    private var delegado: String? = null

    override fun areNotificationsEnabled(pkg: String): Boolean = false

    override fun getPackageImportance(pkg: String): Int = NotificationManager.IMPORTANCE_NONE

    /** O "não perturbe": desligado. */
    override fun getZenMode(): Int = Settings.Global.ZEN_MODE_OFF

    /** Um canal que já existe fica como está, menos o nome e a descrição, que o app pode mudar. */
    @Synchronized
    override fun createNotificationChannels(
        pkg: String,
        channelsList: ParceledListSlice<*>,
    ) {
        for (canal in channelsList.list.filterIsInstance<NotificationChannel>()) {
            val existente = canais[canal.id]
            if (existente == null) {
                canais[canal.id] = canal
            } else {
                existente.name = canal.name
                existente.description = canal.description
            }
        }
    }

    @Synchronized
    override fun getNotificationChannel(
        callingPkg: String?,
        userId: Int,
        targetPkg: String?,
        channelId: String?,
    ): NotificationChannel? = canais[channelId]

    @Synchronized
    override fun getNotificationChannels(
        callingPkg: String?,
        targetPkg: String?,
        userId: Int,
    ): ParceledListSlice<NotificationChannel> = ParceledListSlice(canais.values.toList())

    @Synchronized
    override fun deleteNotificationChannel(
        pkg: String?,
        channelId: String?,
    ) {
        canais.remove(channelId)
    }

    /** O app tira as notificações dele: nenhuma foi publicada. */
    override fun cancelAllNotifications(
        pkg: String,
        userId: Int,
    ) = Unit

    /** As notificações do app à vista: nenhuma foi publicada. */
    override fun getAppActiveNotifications(
        callingPkg: String,
        userId: Int,
    ): ParceledListSlice<StatusBarNotification> = ParceledListSlice(emptyList())

    /** O pacote que pode publicar pelo app, que o próprio app escolhe; nulo, só ele mesmo. */
    @Synchronized
    override fun setNotificationDelegate(
        callingPkg: String,
        delegate: String?,
    ) {
        check(callingPkg == pacote) { "delegado de outro pacote: $callingPkg" }
        delegado = delegate
    }

    @Synchronized
    override fun getNotificationDelegate(callingPkg: String): String? = delegado

    companion object {
        const val NOME = "notification"
    }
}
