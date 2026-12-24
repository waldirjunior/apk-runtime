// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.res.AssetManager
import java.io.File

/**
 * Os recursos do sistema (o framework-res) do Runtime (Degrau B, B.4). O AssetManager do framework
 * os procura em /system/framework/framework-res.apk, caminho fixo no Java que não existe no macOS;
 * como o zygote faz no Android, o Runtime os cria antes de qualquer AssetManager, com o caminho da
 * raiz do sistema dele ($ANDROID_ROOT), sem substituir classe do framework.
 */
object RecursosDoSistema {
    private var instalados: File? = null

    /** Cria os recursos do sistema a partir da raiz do sistema dada; uma vez só por processo. */
    @Synchronized
    fun instalar(raizDoSistema: File): File {
        instalados?.let { return it }
        val apk = File(raizDoSistema, "framework/framework-res.apk")
        check(apk.isFile) { "framework-res ausente em $apk" }
        System.loadLibrary("android_runtime")
        AssetManager.createSystemAssetsInZygoteLocked(false, apk.path)
        instalados = apk
        return apk
    }

    /** Os recursos do sistema na raiz de $ANDROID_ROOT. */
    fun instalar(): File = instalar(File(checkNotNull(System.getenv("ANDROID_ROOT")) { "ANDROID_ROOT não definido" }))
}
