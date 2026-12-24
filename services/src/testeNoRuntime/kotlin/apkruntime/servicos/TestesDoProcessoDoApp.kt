// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.Manifest
import android.app.ActivityThread
import android.app.IApplicationThread
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.Looper
import android.os.Process
import android.webkit.MimeTypeMap
import java.io.File
import java.net.URLConnection
import kotlin.system.exitProcess

/**
 * Testes do processo do app (Degrau B, B.5), dentro do Runtime: os contratos do gerente de
 * atividades e do gerente de pacotes falsos e o caminho do handleBindApplication do framework até
 * Application.onCreate do app. Recebe o hello-kotlin.apk. Imprime um marcador por caso e sai com
 * erro na primeira falha.
 */
object TestesDoProcessoDoApp {
    /**
     * O gerente de atividades do Runtime com um passo a mais, só do teste: depois de entregar a
     * aplicação, espera a thread principal ficar ociosa, o que só acontece depois de a mensagem
     * BIND_APPLICATION correr (handleBindApplication terminou), e confere o processo ali.
     */
    private class AtividadesDoTeste(
        apk: ApkLido,
        configuracao: Configuration,
        tarefas: ServicoDeTarefas,
    ) : ServicoDeAtividades(apk, configuracao, tarefas) {
        override fun attachApplication(
            app: IApplicationThread,
            startSeq: Long,
        ) {
            super.attachApplication(app, startSeq)
            Looper.myQueue().addIdleHandler {
                depoisDoBind(this)
                exitProcess(0)
            }
        }
    }

    /** A aplicação que o ActivityThread recebeu em bindApplication e guardou em handleBindApplication. */
    private fun aplicacaoRecebida(): ApplicationInfo {
        val thread = ActivityThread.currentActivityThread()
        val dados =
            ActivityThread::class.java
                .getDeclaredField("mBoundApplication")
                .apply { isAccessible = true }
                .get(thread)
        return dados.javaClass
            .getDeclaredField("appInfo")
            .apply { isAccessible = true }
            .get(dados) as ApplicationInfo
    }

    private fun depoisDoBind(atividades: ServicoDeAtividades) {
        val recebida = aplicacaoRecebida()
        println(
            "ok bindApplication entregue: processo ${ActivityThread.currentProcessName()}, " +
                "Application ${recebida.className}, uid ${recebida.uid}, dados em ${recebida.dataDir}",
        )
        val aplicacao = checkNotNull(ActivityThread.currentApplication()) { "sem Application depois do bind" }
        check(aplicacao.javaClass.name == recebida.className) { "Application ${aplicacao.javaClass.name}" }
        println("ok Application.onCreate do app: ${aplicacao.javaClass.name}, pacote ${aplicacao.packageName}")
        check(atividades.pronto) { "sem finishAttachApplication" }
        println("ok finishAttachApplication: o processo terminou o bind")
        try {
            atividades.attachApplication(ActivityThread.currentActivityThread().applicationThread, 0)
            throw AssertionError("o segundo attachApplication foi aceito")
        } catch (e: IllegalStateException) {
            println("ok segundo attachApplication recusado: ${e.message}")
        }
    }

    private fun permissoes(atividades: ServicoDeAtividades) {
        val uid = Process.myUid()
        val negada = atividades.checkPermissionForDevice(Manifest.permission.STATUS_BAR_SERVICE, 0, uid, 0)
        check(negada == PackageManager.PERMISSION_DENIED) { "STATUS_BAR_SERVICE: $negada" }
        println("ok checkPermission negada ao app: ${Manifest.permission.STATUS_BAR_SERVICE}, que o manifesto não pede")
        try {
            atividades.checkPermissionForDevice(Manifest.permission.STATUS_BAR_SERVICE, 0, Process.SYSTEM_UID, 0)
            throw AssertionError("checkPermission de outro uid foi atendido")
        } catch (e: MetodoNaoAtendido) {
            println("ok ${e.message}")
        }
    }

    private fun pacotes(apk: ApkLido) {
        val aplicacao = apk.aplicacao.apply { uid = Process.myUid() }
        val permissoes = File(System.getenv("ANDROID_ROOT"), "etc/permissions")
        val pacotes = ServicoDePacotes(apk, permissoes)
        check(pacotes.getPackagesForUid(aplicacao.uid).contentEquals(arrayOf(aplicacao.packageName)))
        check(pacotes.getPackagesForUid(aplicacao.uid + 1) == null)
        println("ok getPackagesForUid: ${aplicacao.packageName} só no uid ${aplicacao.uid}")
        val lida = checkNotNull(pacotes.getApplicationInfo(aplicacao.packageName, 0, 0)) { "getApplicationInfo do app" }
        check(lida !== aplicacao && lida.packageName == aplicacao.packageName && lida.uid == aplicacao.uid)
        check(pacotes.getApplicationInfo("android", 0, 0) == null && pacotes.getApplicationInfo(aplicacao.packageName, 0, 10) == null)
        println("ok getApplicationInfo: cópia da aplicação do app no usuário 0; outro pacote ou usuário, nulo")
        val info = checkNotNull(pacotes.getPackageInfo(aplicacao.packageName, 0, 0))
        check(info.packageName == aplicacao.packageName && info.applicationInfo?.uid == aplicacao.uid)
        check(pacotes.getPackageInfo("android", 0, 0) == null && pacotes.getPackageInfo(aplicacao.packageName, 0, 10) == null)
        println("ok getPackageInfo: ${info.packageName} ${info.versionName} (${info.longVersionCode}), uid ${info.applicationInfo?.uid}")
        pacotes.notifyDexLoad(aplicacao.packageName, mutableMapOf(aplicacao.sourceDir to "PCL[]"), "arm64")
        println("ok notifyDexLoad aceito sem compilação")
        check(!pacotes.hasSystemFeature("android.hardware.vulkan.version", 0))
        println("ok hasSystemFeature: nenhum recurso declarado em ${permissoes.path}")
        val declarados = File("/data/local/tmp/recursos-do-teste").apply { mkdirs() }
        File(declarados, "a.xml").writeText(
            "<permissions><feature name=\"android.software.x\" version=\"2\"/>" +
                "<feature name=\"android.software.y\"/></permissions>",
        )
        File(declarados, "b.xml").writeText("<permissions><unavailable-feature name=\"android.software.y\"/></permissions>")
        val comRecursos = ServicoDePacotes(apk, declarados)
        check(comRecursos.hasSystemFeature("android.software.x", 2) && !comRecursos.hasSystemFeature("android.software.x", 3))
        check(!comRecursos.hasSystemFeature("android.software.y", 0))
        declarados.deleteRecursively()
        println("ok hasSystemFeature: versão declarada, e unavailable-feature tira o recurso")
        try {
            pacotes.getInstalledPackages(0, 0)
            throw AssertionError("getInstalledPackages foi atendido")
        } catch (e: MetodoNaoAtendido) {
            println("ok ${e.message}")
        }
    }

    /** O mapa de tipos que o RuntimeInit do Android instala, e não o mínimo do libcore. */
    private fun tiposDeArquivo() {
        val tipos =
            mapOf(
                "svg" to "image/svg+xml",
                "woff2" to "font/woff2",
                "wasm" to "application/wasm",
                "apk" to "application/vnd.android.package-archive",
            )
        val mapa = MimeTypeMap.getSingleton()
        for ((extensao, tipo) in tipos) {
            val porCaminho = URLConnection.guessContentTypeFromName("/pasta/arquivo.$extensao")
            val obtidos = listOf(mapa.getMimeTypeFromExtension(extensao), porCaminho, mapa.getExtensionFromMimeType(tipo))
            check(obtidos == listOf(tipo, tipo, extensao)) { "$extensao: $obtidos" }
        }
        println("ok tipos de arquivo por MimeTypeMap e por URLConnection: ${tipos.keys.joinToString()}")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val atividades = ProcessoDoApp.preparar(File(argumentos[0]), ::AtividadesDoTeste)
        try {
            atividades.getRunningAppProcesses()
            throw AssertionError("getRunningAppProcesses foi atendido")
        } catch (e: MetodoNaoAtendido) {
            println("ok ${e.message}")
        }
        tiposDeArquivo()
        permissoes(atividades)
        pacotes(LeitorDeApk.ler(File(argumentos[0])))
        ProcessoDoApp.executar()
    }
}
