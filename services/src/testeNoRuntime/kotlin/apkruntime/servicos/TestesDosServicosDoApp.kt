// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.Manifest.permission.ACCESS_NETWORK_STATE
import android.Manifest.permission.CAMERA
import android.Manifest.permission.STATUS_BAR_SERVICE
import android.app.ActivityManager
import android.app.IApplicationThread
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.ComponentName
import android.content.IIntentReceiver
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.content.pm.ParceledListSlice
import android.content.res.AssetManager
import android.content.res.Configuration
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.Messenger
import android.os.PowerManager
import android.os.Process
import apkruntime.servicos.NavegadorDoMac.Abertura
import java.io.File
import java.lang.reflect.Proxy

/**
 * Contratos do que o Orca Mobile pediu e o Runtime não tinha (Degrau 5), por método, sobre o APK de
 * teste com um componente e uma permissão de cada tipo (b4/AndroidManifest-sem-atividade-de-entrada.xml).
 * Imprime um marcador por caso e sai com erro na primeira falha.
 */
object TestesDosServicosDoApp {
    private const val AVISO = "apkruntime.hello.AVISO"

    private fun recusado(
        metodo: String,
        chamar: () -> Unit,
    ) {
        try {
            chamar()
        } catch (e: MetodoNaoAtendido) {
            check(metodo in e.message.orEmpty()) { e.message.orEmpty() }
            println("ok ${e.message}")
            return
        }
        throw AssertionError("$metodo foi atendido")
    }

    private fun permissoes(
        apk: ApkLido,
        servico: ServicoDePermissoes,
    ) {
        val propria = "${apk.pacote}.PROPRIA"
        check(apk.permissoes.concedidas == setOf(ACCESS_NETWORK_STATE, propria)) { "${apk.permissoes.concedidas}" }
        println("ok permissões do manifesto: a normal e a do próprio app, concedidas; perigosa, de assinatura e de quem falta, negadas")
        servico.app = apk
        for ((permissao, decisao) in mapOf(
            ACCESS_NETWORK_STATE to PackageManager.PERMISSION_GRANTED,
            CAMERA to PackageManager.PERMISSION_DENIED,
            STATUS_BAR_SERVICE to PackageManager.PERMISSION_DENIED,
            android.Manifest.permission.VIBRATE to PackageManager.PERMISSION_DENIED,
        )) {
            check(servico.checkPermission(apk.pacote, permissao, "", 0) == decisao) { permissao }
            check(apk.permissoes.decisao(permissao) == decisao) { permissao }
        }
        check(servico.checkPermission("outro.app", ACCESS_NETWORK_STATE, "", 0) == PackageManager.PERMISSION_DENIED)
        check(!servico.shouldShowRequestPermissionRationale(apk.pacote, CAMERA, 0, 0))
        println("ok checkPermission: a decisão do app; a que o manifesto não pede e a de outro pacote, negadas")
    }

    private fun pacotes(apk: ApkLido) {
        val pacotes = ServicoDePacotes(apk, File(System.getenv("ANDROID_ROOT"), "etc/permissions"))
        check(pacotes.getApplicationInfo(apk.pacote, 0, 0)!!.metaData == null)
        val comDados = pacotes.getApplicationInfo(apk.pacote, PackageManager.GET_META_DATA.toLong(), 0)!!
        check(comDados.metaData.getString("do.app") == "sim")
        println("ok getApplicationInfo: os meta-data só com GET_META_DATA")
        val info = pacotes.getPackageInfo(apk.pacote, PackageManager.GET_PERMISSIONS.toLong(), 0)!!
        val concedidas =
            info.requestedPermissions!!
                .filterIndexed { i, _ ->
                    info.requestedPermissionsFlags!![i] and PackageInfo.REQUESTED_PERMISSION_GRANTED != 0
                }
        check(concedidas.toSet() == apk.permissoes.concedidas) { "$concedidas" }
        println("ok getPackageInfo(GET_PERMISSIONS): as concedidas marcadas")
        val autoridade = "${apk.pacote}.provedor"
        check(pacotes.resolveContentProvider(autoridade, 0, 0)!!.metaData == null)
        val provedor = pacotes.resolveContentProvider(autoridade, PackageManager.GET_META_DATA.toLong(), 0)!!
        check(provedor.metaData.getString("caminhos") == "files" && pacotes.resolveContentProvider("outra", 0, 0) == null)
        println("ok resolveContentProvider: o provedor do app pela autoridade; outra, nulo")

        fun receptores(intencao: Intent) =
            pacotes.queryIntentReceivers(intencao, null, 0, 0).list.map { it.activityInfo.name.substringAfterLast('.') }
        check(receptores(Intent(AVISO)) == listOf("ReceptorPrimeiro", "Receptor")) { "${receptores(Intent(AVISO))}" }
        check(receptores(Intent().setComponent(ComponentName(apk.pacote, "${apk.pacote}.Receptor"))) == listOf("Receptor"))
        check(receptores(Intent("outra")).isEmpty() && receptores(Intent(AVISO).setPackage("outro.app")).isEmpty())
        check(pacotes.queryIntentContentProviders(Intent("androidx.content.action.LOAD_EMOJI_FONT"), null, 0, 0).list.isEmpty())
        println("ok queryIntentReceivers e queryIntentContentProviders: os do manifesto, do mais prioritário ao menos")

        fun abre(
            intencao: Intent,
            flags: Int = PackageManager.MATCH_DEFAULT_ONLY,
        ) = pacotes
            .resolveIntent(intencao, null, flags.toLong(), 0)
            ?.activityInfo
            ?.name
            ?.substringAfterLast('.')
        check(abre(Intent(Intent.ACTION_VIEW, Uri.parse("hello://tela"))) == "MainActivity")
        val web = pacotes.resolveIntent(Intent(Intent.ACTION_VIEW, Uri.parse("https://exemplo.invalid/")), null, 0, 0)!!
        check(web.activityInfo.packageName == NavegadorDoMac.PACOTE && web.isDefault)
        val daWeb = { endereco: String -> Intent(Intent.ACTION_VIEW, Uri.parse(endereco)) }
        val semNavegador = Intent.FLAG_ACTIVITY_REQUIRE_NON_BROWSER
        for (deOutro in listOf(
            daWeb("https://usuario:senha@exemplo.invalid/"),
            daWeb("file:///etc/hosts"),
            daWeb("orca://pair"),
            daWeb("mailto:a@exemplo.invalid"),
            daWeb("https://exemplo.invalid/").setPackage("com.android.chrome"),
            daWeb("https://exemplo.invalid/").addFlags(semNavegador),
            daWeb("https://exemplo.invalid/").setAction(Intent.ACTION_EDIT),
        )) {
            check(abre(deOutro) == null) { "$deOutro" }
        }
        val semPadrao = Intent("${apk.pacote}.ABRIR")
        check(abre(semPadrao) == null && abre(semPadrao, 0) == "SemCategoriaPadrao")
        check(abre(Intent().setComponent(ComponentName(apk.pacote, "${apk.pacote}.SemCategoriaPadrao"))) == "SemCategoriaPadrao")
        check(abre(Intent().setComponent(ComponentName(apk.pacote, "${apk.pacote}.Desligada"))) == null)
        println("ok resolveIntent: a Activity do app que aceita a intenção; endereço da web, o navegador do Mac")
        @Suppress("DEPRECATION")
        check(pacotes.getInstallerPackageName(apk.pacote) == null)
        check(
            pacotes.getInstallSourceInfo(apk.pacote, 0)!!.installingPackageName == null &&
                pacotes.getInstallSourceInfo("outro.app", 0) == null,
        )
        println("ok getInstallSourceInfo: nenhuma loja instalou o app")
    }

    /** Um IApplicationThread que só anota o que o gerente de atividades manda entregar. */
    private class AppAnotado {
        val entregas = mutableListOf<String>()
        val app =
            Proxy.newProxyInstance(IApplicationThread::class.java.classLoader, arrayOf(IApplicationThread::class.java)) {
                _,
                metodo,
                argumentos,
                ->
                when (metodo.name) {
                    "scheduleReceiver" -> entregas += (argumentos!![1] as ActivityInfo).name.substringAfterLast('.')
                    "scheduleRegisteredReceiver" -> entregas += "registrado " + (argumentos!![1] as Intent).action
                    else -> error("chamada inesperada: ${metodo.name}")
                }
                null
            } as IApplicationThread

        fun tirar() = entregas.toList().also { entregas.clear() }
    }

    private class Receptor : IIntentReceiver.Stub() {
        override fun performReceive(
            intent: Intent?,
            resultCode: Int,
            data: String?,
            extras: Bundle?,
            ordered: Boolean,
            sticky: Boolean,
            sendingUser: Int,
        ) = error("a entrega passa pelo IApplicationThread")
    }

    private fun transmissoes(apk: ApkLido) {
        val transmissoes = Transmissoes(apk)
        val anotado = AppAnotado()
        val receptor = Receptor()

        fun enviar(
            intencao: Intent,
            exigidas: List<String> = emptyList(),
        ): List<String> {
            transmissoes.enviar(anotado.app, intencao, null, exigidas)
            return anotado.tirar()
        }
        check(enviar(Intent(AVISO)).sorted() == listOf("Receptor", "ReceptorPrimeiro"))
        transmissoes.registrar(receptor, IntentFilter(AVISO))
        transmissoes.registrar(receptor, IntentFilter(AVISO))
        check(enviar(Intent(AVISO)).count { it == "registrado $AVISO" } == 1)
        println("ok transmissão: aos receptores do manifesto e uma vez a cada registrado")
        check(enviar(Intent().setComponent(ComponentName(apk.pacote, "${apk.pacote}.Receptor"))) == listOf("Receptor"))
        check(enviar(Intent(AVISO).setPackage("com.google.android.gms")).isEmpty() && enviar(Intent("outra")).isEmpty())
        check(enviar(Intent(AVISO), listOf(CAMERA)).isEmpty() && enviar(Intent(AVISO), listOf(ACCESS_NETWORK_STATE)).size == 3)
        println("ok transmissão: ao componente pedido; a pacote ausente ou sem a permissão exigida, a ninguém")
        transmissoes.remover(receptor)
        check(enviar(Intent(AVISO)).none { it.startsWith("registrado") })
        println("ok transmissão: receptor removido não recebe")
    }

    private fun conectividade(apk: ApkLido) {
        val servico = ServicoDeConectividade(apk.permissoes)
        check(servico.activeNetwork == null && servico.activeNetworkInfo == null && servico.activeLinkProperties == null)
        check(servico.allNetworks.isEmpty() && servico.allNetworkInfo.isEmpty() && servico.isActiveNetworkMetered)
        check(
            servico.getNetworkInfo(1) == null && servico.getNetworkCapabilities(null, null, null) == null &&
                servico.getLinkProperties(null) == null,
        )
        check(servico.getProxyForNetwork(null) == null && servico.enabledConnectivityManagerFeatures == 0L)
        check(servico.restrictBackgroundStatusByCaller == ConnectivityManager.RESTRICT_BACKGROUND_STATUS_DISABLED)
        println("ok conectividade: nenhuma rede, nem ativa nem outra, e sem proxy")
        val destino = Messenger(Binder())
        val padrao = servico.requestNetwork(0, null, NetworkRequest.Type.TRACK_DEFAULT.ordinal, destino, 0, null, -1, 0, null, null, 0)
        val ouvinte = servico.listenForNetwork(NetworkCapabilities(), destino, null, 0, null, null, 0)
        check(
            padrao.type == NetworkRequest.Type.TRACK_DEFAULT && ouvinte.type == NetworkRequest.Type.LISTEN &&
                padrao.requestId != ouvinte.requestId,
        )
        servico.releaseNetworkRequest(padrao)
        println("ok conectividade: quem acompanha as redes é registrado, cada um com o seu número")
        recusado("requestNetwork(tipo REQUEST)") {
            servico.requestNetwork(0, NetworkCapabilities(), NetworkRequest.Type.REQUEST.ordinal, destino, 0, null, -1, 0, null, null, 0)
        }
        val semPermissao =
            ServicoDeConectividade(
                PermissoesDoApp(
                    emptySet(),
                    emptySet(),
                    AssetManager.getSystem(),
                ),
            )
        try {
            semPermissao.activeNetwork
            throw AssertionError("getActiveNetwork sem permissão foi atendido")
        } catch (e: SecurityException) {
            println("ok conectividade: sem ACCESS_NETWORK_STATE, SecurityException")
        }
        check(ConnectivityManager.getProcessDefaultNetwork() == null && ConnectivityManager.setProcessDefaultNetwork(null))
        println("ok ConnectivityManager do framework: o processo não está ligado a rede nenhuma")
    }

    private fun notificacoes(pacote: String) {
        val servico = ServicoDeNotificacoes(pacote)
        check(
            !servico.areNotificationsEnabled(pacote) && servico.getPackageImportance(pacote) == NotificationManager.IMPORTANCE_NONE &&
                servico.zenMode == 0,
        )
        println("ok notificações desligadas para o app")

        fun canal(nome: String) = ParceledListSlice(listOf(NotificationChannel("a", nome, NotificationManager.IMPORTANCE_HIGH)))
        servico.createNotificationChannels(pacote, canal("Um"))
        servico.createNotificationChannels(pacote, canal("Outro"))
        check(
            servico
                .getNotificationChannels(pacote, pacote, 0)
                .list
                .single()
                .name == "Outro",
        )
        check(servico.getNotificationChannel(pacote, 0, pacote, "a") != null)
        check(servico.getNotificationChannel(pacote, 0, pacote, "b") == null)
        servico.deleteNotificationChannel(pacote, "a")
        check(servico.getNotificationChannels(pacote, pacote, 0).list.isEmpty())
        println("ok canais de notificação: criar, mudar o nome, ler e apagar")
        servico.setNotificationDelegate(pacote, "com.google.android.gms")
        check(servico.getNotificationDelegate(pacote) == "com.google.android.gms")
        servico.setNotificationDelegate(pacote, null)
        check(servico.getNotificationDelegate(pacote) == null)
        servico.cancelAllNotifications(pacote, 0)
        check(servico.getAppActiveNotifications(pacote, 0).list.isEmpty())
        println("ok delegado de notificações guardado e tirado; ler e tirar as publicadas, que não há, não falha")
        recusado("enqueueNotificationWithTag") { servico.enqueueNotificationWithTag(pacote, pacote, null, 1, null, 0) }
    }

    private fun energia() {
        val servico = ServicoDeEnergia()
        val trava = Binder()
        servico.acquireWakeLock(trava, PowerManager.PARTIAL_WAKE_LOCK, "t", "p", null, null, 0, null)
        servico.releaseWakeLock(trava, 0)
        println("ok trava de processador: guardada e solta")
        @Suppress("DEPRECATION")
        recusado("acquireWakeLock(nível") {
            servico.acquireWakeLock(trava, PowerManager.SCREEN_BRIGHT_WAKE_LOCK, "t", "p", null, null, 0, null)
        }
    }

    private fun atividades(apk: ApkLido) {
        var abertura = Abertura.ABERTO
        val mandados = mutableListOf<String>()
        val navegador = { endereco: String -> abertura.also { mandados += endereco } }
        val tarefas = ServicoDeTarefas(apk, Configuration(), navegador) { error("nenhuma Activity termina neste teste") }

        fun abrir(intencao: Intent) = tarefas.startActivity(null, apk.pacote, null, intencao, null, null, null, -1, 0, null, null)
        val endereco = "https://exemplo.invalid/a?b=ç"
        val daWeb = Intent(Intent.ACTION_VIEW, Uri.parse(endereco))
        for ((resposta, codigo) in listOf(
            Abertura.ABERTO to ActivityManager.START_SUCCESS,
            Abertura.FORA_DA_FRENTE to ActivityManager.START_ABORTED,
            Abertura.SEM_ACAO_DO_USUARIO to ActivityManager.START_ABORTED,
            Abertura.ENDERECO_RECUSADO to ActivityManager.START_INTENT_NOT_RESOLVED,
            Abertura.SEM_NAVEGADOR to ActivityManager.START_INTENT_NOT_RESOLVED,
        )) {
            abertura = resposta
            check(abrir(daWeb) == codigo) { "$resposta" }
        }
        check(mandados == List(5) { endereco }) { "$mandados" }
        println("ok startActivity de um endereço da web: ao navegador, e barrado sem o app na frente ou sem ação do usuário")
        check(abrir(Intent(Intent.ACTION_VIEW, Uri.parse("https://u:s@exemplo.invalid"))) == ActivityManager.START_INTENT_NOT_RESOLVED)
        check(abrir(Intent(Intent.ACTION_VIEW, Uri.parse("orca://pair"))) == ActivityManager.START_INTENT_NOT_RESOLVED)
        check(mandados.size == 5)
        check(abrir(Intent("x").setPackage("com.android.vending")) == ActivityManager.START_INTENT_NOT_RESOLVED)
        println("ok startActivity: sem app que atenda, a intenção não é resolvida")
        recusado("startActivity(outra Activity do app)") {
            abrir(Intent().setComponent(ComponentName(apk.pacote, "${apk.pacote}.MainActivity")))
        }
        val servico = ServicoDeAtividades(apk, Configuration(), tarefas)
        recusado("broadcastIntentWithFeature(ordenada") {
            servico.broadcastIntentWithFeature(
                null,
                null,
                Intent(AVISO),
                null,
                Receptor(),
                0,
                null,
                null,
                null,
                null,
                null,
                0,
                null,
                true,
                false,
                0,
            )
        }
        check(servico.registerReceiverWithFeature(null, apk.pacote, null, null, Receptor(), IntentFilter("x"), null, 0, 0) == null)
        println("ok registerReceiver: nenhuma transmissão guardada")
        val memoria = ActivityManager.MemoryInfo().also(servico::getMemoryInfo)
        check(memoria.availMem in 1..memoria.totalMem && !memoria.lowMemory) { "${memoria.availMem} de ${memoria.totalMem}" }
        val estado = ActivityManager.RunningAppProcessInfo().also(servico::getMyMemoryState)
        check(estado.pid == Process.myPid() && estado.importance == ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND)
        println("ok memória: a do Mac, e o processo em primeiro plano")
        check(servico.getHistoricalProcessExitReasons(apk.pacote, 0, 5, 0).list.isEmpty())
        servico.setProcessStateSummary(ByteArray(128))
        servico.setProcessStateSummary(null)
        check(runCatching { servico.setProcessStateSummary(ByteArray(129)) }.exceptionOrNull() is IllegalArgumentException)
        println("ok saídas do processo: nenhuma registrada, e o resumo do app no limite do Android")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val raiz = RecursosDoSistema.instalar().parentFile.parentFile
        val servicoDePermissoes = ServicoDePermissoes(File(raiz, "etc/permissions/platform.xml"))
        RegistroDeServicos.instalar().registrar(ServicoDePermissoes.NOME, servicoDePermissoes)
        val apk = LeitorDeApk.ler(File(argumentos[0]))
        permissoes(apk, servicoDePermissoes)
        pacotes(apk)
        transmissoes(apk)
        conectividade(apk)
        notificacoes(apk.pacote)
        energia()
        atividades(apk)
    }
}
