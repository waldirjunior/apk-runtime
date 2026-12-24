// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.pm.PackageManager
import android.content.pm.PermissionInfo
import android.content.res.AssetManager
import org.xmlpull.v1.XmlPullParser

/**
 * O que o gerente de permissões do Android decide na instalação sobre cada permissão que o manifesto
 * do app pede, pelo nível de proteção de quem a define: o sistema (o manifesto do framework-res) ou o
 * próprio app. A de nível normal é concedida; a perigosa espera o usuário, a quem o Runtime ainda não
 * pergunta, e fica negada; a de assinatura só vale para quem a define, aqui o próprio app. A que
 * ninguém define, como as do Play Services num aparelho sem ele, é negada.
 */
class PermissoesDoApp(
    val pedidas: Set<String>,
    private val definidasPeloApp: Set<String>,
    private val sistema: AssetManager,
) {
    private val niveisDoSistema: Map<String, Int> by lazy { lerNiveis() }

    val concedidas: Set<String> by lazy { pedidas.filterTo(mutableSetOf(), ::concedida) }

    fun decisao(permissao: String): Int =
        if (permissao in pedidas && concedida(permissao)) {
            PackageManager.PERMISSION_GRANTED
        } else {
            PackageManager.PERMISSION_DENIED
        }

    private fun concedida(permissao: String): Boolean =
        permissao in definidasPeloApp ||
            niveisDoSistema[permissao]?.let { it and PermissionInfo.PROTECTION_MASK_BASE == PermissionInfo.PROTECTION_NORMAL } == true

    private fun lerNiveis(): Map<String, Int> {
        val niveis = mutableMapOf<String, Int>()
        sistema.openXmlResourceParser("AndroidManifest.xml").use { manifesto ->
            while (manifesto.next() != XmlPullParser.END_DOCUMENT) {
                if (manifesto.eventType != XmlPullParser.START_TAG || manifesto.name != "permission") continue
                niveis[manifesto.getAttributeValue(ANDROID, "name")] =
                    manifesto.getAttributeIntValue(ANDROID, "protectionLevel", PermissionInfo.PROTECTION_NORMAL)
            }
        }
        return niveis
    }

    private companion object {
        const val ANDROID = "http://schemas.android.com/apk/res/android"
    }
}
