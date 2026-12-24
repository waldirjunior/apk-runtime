// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.os.Build
import android.webkit.WebView
import android.webkit.WebViewFactory
import dalvik.system.PathClassLoader
import java.io.File
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Proxy

/**
 * O provider de android.webkit do Runtime (Degrau 4, ADR 0024), registrado no lugar em que o
 * WebViewFactory guarda o do pacote do WebView do Android, sem trocar classe do framework. Fica num
 * jar próprio, com carregador próprio, que só o primeiro uso de android.webkit abre: o app sem WebView
 * não carrega nada dele.
 */
object WebViewDoRuntime {
    /** A versão do Chromium do CEF embarcado (fontes.json), que os apps leem no User-Agent e no pacote. */
    const val VERSAO = "158.0.8127.108"

    private const val PACOTE = "apkruntime.webview"
    private const val FABRICA = "apkruntime.webview.Fabrica"

    fun registrar(raizDoSistema: File) {
        val interfaceDaFabrica = Class.forName("android.webkit.WebViewFactoryProvider")
        val fabrica by lazy {
            PathClassLoader(
                File(raizDoSistema, "framework/webview.jar").path,
                File(raizDoSistema, "lib64").path,
                WebViewDoRuntime::class.java.classLoader,
            ).loadClass(FABRICA).getDeclaredConstructor().newInstance()
        }
        val atePrimeiroUso =
            Proxy.newProxyInstance(interfaceDaFabrica.classLoader, arrayOf(interfaceDaFabrica)) { _, metodo, argumentos ->
                try {
                    metodo.invoke(fabrica, *(argumentos ?: emptyArray()))
                } catch (erro: InvocationTargetException) {
                    throw erro.targetException
                }
            }
        guardar("sProviderInstance", atePrimeiroUso)
        guardar("sPackageInfo", pacote())
    }

    /** O que [WebView.getCurrentWebViewPackage] diz: o provider é do Runtime, e não um APK instalado. */
    private fun pacote() =
        PackageInfo().apply {
            packageName = PACOTE
            versionName = VERSAO
            applicationInfo =
                ApplicationInfo().apply {
                    packageName = PACOTE
                    targetSdkVersion = Build.VERSION.SDK_INT
                }
        }

    private fun guardar(
        campo: String,
        valor: Any,
    ) = WebViewFactory::class.java
        .getDeclaredField(campo)
        .apply { isAccessible = true }
        .set(null, valor)
}
