// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.pm.PackageManager
import android.content.pm.permission.SplitPermissionInfoParcelable
import android.util.Xml
import apkruntime.servicos.gerado.IPermissionManagerNaoAtendido
import org.xmlpull.v1.XmlPullParser
import java.io.File

/**
 * O gerente de permissões falso (serviço "permissionmgr", Degrau B, B.4). Atende o que a leitura de
 * APK pelo framework pede: as permissões divididas da plataforma, que o PackageParser aplica ao
 * manifesto, lidas do platform.xml do sistema ($ANDROID_ROOT/etc/permissions/platform.xml), como o
 * SystemConfig do system_server faz. E responde se o app tem uma permissão ([PermissoesDoApp],
 * Degrau 5). Os demais métodos falham com o nome, pela classe gerada.
 */
class ServicoDePermissoes(
    private val platformXml: File,
) : IPermissionManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    private val divididas: List<SplitPermissionInfoParcelable> by lazy { lerDivididas() }

    /** O app da Instalação, que só existe depois de lido, e a leitura já usa este serviço. */
    @Volatile
    var app: ApkLido? = null

    /** A permissão de um pacote: a do app da Instalação; outro pacote não existe e não tem nenhuma. */
    override fun checkPermission(
        packageName: String,
        permissionName: String,
        persistentDeviceId: String,
        userId: Int,
    ): Int = app?.takeIf { it.pacote == packageName }?.permissoes?.decisao(permissionName) ?: PackageManager.PERMISSION_DENIED

    /** Só há o que explicar ao usuário antes de um novo pedido, e o Runtime não pergunta a ele. */
    override fun shouldShowRequestPermissionRationale(
        packageName: String,
        permissionName: String,
        deviceId: Int,
        userId: Int,
    ): Boolean = false

    override fun getSplitPermissions(): MutableList<SplitPermissionInfoParcelable> = divididas.toMutableList()

    private fun lerDivididas(): List<SplitPermissionInfoParcelable> {
        val lidas = mutableListOf<SplitPermissionInfoParcelable>()
        platformXml.inputStream().use { entrada ->
            val leitor = Xml.newPullParser()
            leitor.setInput(entrada, null)
            while (leitor.next() != XmlPullParser.END_DOCUMENT) {
                if (leitor.eventType == XmlPullParser.START_TAG && leitor.name == "split-permission") {
                    lidas += lerDividida(leitor)
                }
            }
        }
        return lidas
    }

    private fun lerDividida(leitor: XmlPullParser): SplitPermissionInfoParcelable {
        val onde = "$platformXml, ${leitor.positionDescription}"
        // O SystemConfig decide pelas flags do aconfig se a entrada vale; o Runtime não as lê do
        // aparelho, e a plataforma do Android 16 não marca nenhuma split-permission com flag.
        check(leitor.getAttributeValue(ANDROID, "featureFlag") == null) { "split-permission com flag em $onde" }
        val nome = checkNotNull(leitor.getAttributeValue(null, "name")) { "split-permission sem name em $onde" }
        val alvo = leitor.getAttributeValue(null, "targetSdk")?.toInt() ?: SEM_LIMITE_DE_SDK
        val novas = mutableListOf<String>()
        val profundidade = leitor.depth
        while (!(leitor.next() == XmlPullParser.END_TAG && leitor.depth == profundidade)) {
            if (leitor.eventType == XmlPullParser.START_TAG && leitor.name == "new-permission") {
                novas += checkNotNull(leitor.getAttributeValue(null, "name")) { "new-permission sem name em $onde" }
            }
        }
        return SplitPermissionInfoParcelable(nome, novas, alvo)
    }

    companion object {
        const val NOME = "permissionmgr"
        private const val ANDROID = "http://schemas.android.com/apk/res/android"

        // Como no SystemConfig: sem targetSdk, a divisão vale para todo app (CUR_DEVELOPMENT + 1).
        private const val SEM_LIMITE_DE_SDK = 10001
    }
}
