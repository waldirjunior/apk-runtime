// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.app.ApplicationThreadConstants
import android.app.ContentProviderHolder
import android.app.IApplicationThread
import android.content.IIntentReceiver
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.content.pm.PackageParser
import android.content.pm.ParceledListSlice
import android.content.pm.ProviderInfo
import android.content.pm.ProviderInfoList
import android.content.pm.pkg.FrameworkPackageUserState
import android.content.res.CompatibilityInfo
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.os.SystemClock
import android.provider.Settings
import apkruntime.servicos.gerado.IActivityManagerNaoAtendido
import com.android.internal.os.ApplicationSharedMemory
import java.util.concurrent.ConcurrentHashMap

/**
 * O gerente de atividades falso (serviço "activity", Degrau B, B.5), no lugar do
 * ActivityManagerService do system_server para o único processo de app do Runtime: quando o
 * ActivityThread do app se anuncia (attachApplication), entrega a ele a aplicação lida do APK
 * (bindApplication), como o system_server faz ao iniciar o processo, com a memória que o
 * system_server compartilha com os apps (ApplicationSharedMemory), criada aqui e entregue ao app só
 * para leitura. Os demais métodos falham com o nome, pela classe gerada.
 */
open class ServicoDeAtividades(
    private val apk: ApkLido,
    private val configuracao: Configuration,
    private val tarefas: ServicoDeTarefas,
) : IActivityManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    private val aplicacao: ApplicationInfo = apk.aplicacao
    private var anunciado = false
    private var sequenciaDeInicio = 0L

    @Volatile
    private var processo: IApplicationThread? = null
    private val transmissoes = Transmissoes(apk)
    private val publicados = ConcurrentHashMap<String, ContentProviderHolder>()
    private val configuracoes: Pair<ProviderInfo, ProvedorDeConfiguracoes> by lazy {
        val informacoes =
            ProviderInfo().apply {
                authority = Settings.AUTHORITY
                packageName = PACOTE_DAS_CONFIGURACOES
                name = ProvedorDeConfiguracoes::class.java.name
                applicationInfo = ApplicationInfo().apply { packageName = PACOTE_DAS_CONFIGURACOES }
                exported = true
            }
        // Como o system_server instala o provedor: sem o Context do processo dele, que o Runtime
        // não tem; o provedor não o usa.
        informacoes to ProvedorDeConfiguracoes().apply { attachInfo(null, informacoes) }
    }

    /** Se o processo do app já avisou, por finishAttachApplication, que terminou o bind. */
    var pronto = false
        private set
    private val memoriaCompartilhada = ApplicationSharedMemory.create()

    override fun attachApplication(
        app: IApplicationThread,
        startSeq: Long,
    ) {
        synchronized(this) {
            check(!anunciado) { "o processo do app já se anunciou" }
            anunciado = true
            sequenciaDeInicio = startSeq
            processo = app
        }
        app.bindApplication(
            aplicacao.processName,
            aplicacao,
            null,
            null,
            false,
            ProviderInfoList.fromList(provedoresDoApp()),
            null,
            null,
            null,
            null,
            null,
            ApplicationThreadConstants.DEBUG_OFF,
            false,
            false,
            false,
            false,
            configuracao,
            CompatibilityInfo.DEFAULT_COMPATIBILITY_INFO,
            null,
            Bundle().apply { putString(Settings.System.TIME_12_24, Idioma.agora.hora.configuracao) },
            Build.UNKNOWN,
            null,
            null,
            LongArray(0),
            LongArray(0),
            null,
            memoriaCompartilhada.readOnlyFileDescriptor,
            SystemClock.elapsedRealtime(),
            SystemClock.uptimeMillis(),
        )
    }

    /**
     * A rede mudou: o app esquece os endereços que procurou e as conexões que guardou para o próximo
     * pedido, que podem não valer mais.
     */
    fun redeMudou() {
        processo?.clearDnsCache()
    }

    /**
     * O fuso horário mudou, já na propriedade do sistema: como no Android, o processo o relê, e o app
     * recebe ACTION_TIMEZONE_CHANGED. Não é uma mudança de configuração, e nenhuma Activity é recriada.
     */
    fun fusoMudou(nome: String) {
        val app = synchronized(this) { processo } ?: return
        app.updateTimeZone()
        transmitir(app, Intent(Intent.ACTION_TIMEZONE_CHANGED).putExtra(Intent.EXTRA_TIMEZONE, nome))
    }

    /** Os idiomas mudaram, já na configuração do app: ele também recebe ACTION_LOCALE_CHANGED. */
    fun idiomasMudaram() {
        val app = synchronized(this) { processo } ?: return
        transmitir(app, Intent(Intent.ACTION_LOCALE_CHANGED))
    }

    /**
     * A pessoa escolheu outro formato de hora, já nas configurações do sistema: o processo passa a usá-lo,
     * e o app recebe ACTION_TIME_CHANGED, como o Android faz ao mudar a opção.
     */
    fun formatoDeHoraMudou(hora: Idioma.Hora) {
        val app = synchronized(this) { processo } ?: return
        app.updateTimePrefs(hora.preferencia)
        transmitir(app, Intent(Intent.ACTION_TIME_CHANGED).putExtra(Intent.EXTRA_TIME_PREF_24_HOUR_FORMAT, hora.preferencia))
    }

    private fun transmitir(
        app: IApplicationThread,
        intencao: Intent,
    ) = transmissoes.enviar(app, intencao, null, emptyList())

    /**
     * Os provedores de conteúdo ligados no manifesto, que o ActivityThread cria antes de
     * Application.onCreate, na ordem do initOrder, do maior para o menor. O Runtime tem um processo só
     * por app, e o que o manifesto põe em outro processo fica de fora, como no Android até alguém o pedir.
     */
    @Suppress("DEPRECATION")
    private fun provedoresDoApp(): List<ProviderInfo> =
        apk.analisado.providers
            .filter { it.info.enabled && (it.info.processName ?: aplicacao.processName) == aplicacao.processName }
            .mapNotNull {
                PackageParser.generateProviderInfo(it, PackageManager.GET_URI_PERMISSION_PATTERNS, FrameworkPackageUserState.DEFAULT, 0)
            }.sortedByDescending { it.initOrder }

    /** Os provedores do app já criados, que o ActivityManagerService guarda para quem os pedir. */
    override fun publishContentProviders(
        caller: IApplicationThread,
        providers: List<ContentProviderHolder>,
    ) {
        for (publicado in providers) {
            publicado.info.authority
                .split(';')
                .forEach { publicados[it] = publicado }
        }
    }

    /**
     * O fim do bind: Application.onCreate já rodou. Para o ActivityManagerService, o processo está
     * pronto, e ele entrega então o que estiver pendente para o app: aqui, a Activity de entrada do
     * APK, que o gerente de tarefas lança.
     */
    override fun finishAttachApplication(
        startSeq: Long,
        timestampApplicationOnCreateNs: Long,
    ) {
        val app =
            synchronized(this) {
                check(anunciado && startSeq == sequenciaDeInicio) { "finishAttachApplication de processo que não se anunciou" }
                check(!pronto) { "finishAttachApplication repetido" }
                pronto = true
                checkNotNull(processo)
            }
        tarefas.lancarAtividadeDeEntrada(app)
    }

    /**
     * O provedor de conteúdo pelo nome da autoridade: os que o app publicou e o das configurações do
     * sistema ([ProvedorDeConfiguracoes]), no mesmo processo; outra autoridade não existe, e o
     * serviço devolve nulo, como o ActivityManagerService para provedor não instalado.
     */
    override fun getContentProvider(
        caller: IApplicationThread,
        callingPackage: String,
        name: String,
        userId: Int,
        stable: Boolean,
    ): ContentProviderHolder? {
        if (name != Settings.AUTHORITY) return publicados[name]
        return ContentProviderHolder(configuracoes.first).apply {
            provider = configuracoes.second.iContentProvider
            noReleaseNeeded = true
        }
    }

    /**
     * A permissão de um uid, que o ActivityManagerService responde pelo gerente de permissões: para o
     * uid do app, a decisão de [PermissoesDoApp]. Sobre outro uid, falha com o nome.
     */
    override fun checkPermissionForDevice(
        permission: String,
        pid: Int,
        uid: Int,
        deviceId: Int,
    ): Int {
        if (uid == aplicacao.uid) return apk.permissoes.decisao(permission)
        throw NaoAtendido.falha("android.app.IActivityManager", "checkPermissionForDevice($permission, uid $uid)")
    }

    /** Registra um receptor de transmissões; nenhuma fica guardada para entregar no registro. */
    override fun registerReceiverWithFeature(
        caller: IApplicationThread?,
        callerPackage: String?,
        callingFeatureId: String?,
        receiverId: String?,
        receiver: IIntentReceiver?,
        filter: IntentFilter,
        requiredPermission: String?,
        userId: Int,
        flags: Int,
    ): Intent? {
        if (receiver != null) transmissoes.registrar(receiver, filter)
        return null
    }

    override fun unregisterReceiver(receiver: IIntentReceiver) = transmissoes.remover(receiver)

    /**
     * Uma transmissão do app, entregue aos receptores dele. A ordenada e a que espera resultado, que
     * passam por um receptor de cada vez, falham com o nome.
     */
    override fun broadcastIntentWithFeature(
        caller: IApplicationThread?,
        callingFeatureId: String?,
        intent: Intent,
        resolvedType: String?,
        resultTo: IIntentReceiver?,
        resultCode: Int,
        resultData: String?,
        map: Bundle?,
        requiredPermissions: Array<String>?,
        excludePermissions: Array<String>?,
        excludePackages: Array<String>?,
        appOp: Int,
        options: Bundle?,
        serialized: Boolean,
        sticky: Boolean,
        userId: Int,
    ): Int {
        if (serialized || sticky || resultTo != null) {
            throw NaoAtendido.falha("android.app.IActivityManager", "broadcastIntentWithFeature(ordenada, guardada ou com resultado)")
        }
        val app = checkNotNull(synchronized(this) { processo }) { "transmissão de processo que não se anunciou" }
        transmissoes.enviar(app, intent, resolvedType, requiredPermissions.orEmpty().toList())
        return ActivityManager.BROADCAST_SUCCESS
    }

    /** A memória do Mac. Falta memória quando sobra menos que o [LIMIAR_DE_MEMORIA] do Android. */
    override fun getMemoryInfo(outInfo: ActivityManager.MemoryInfo) {
        outInfo.totalMem = Process.getTotalMemory()
        outInfo.advertisedMem = Process.getAdvertisedMem()
        outInfo.availMem = Process.getFreeMemory()
        outInfo.threshold = LIMIAR_DE_MEMORIA
        outInfo.lowMemory = outInfo.availMem < outInfo.threshold
    }

    /** Como os processos do app terminaram antes: o Runtime não guarda esse registro, e não há nenhum. */
    override fun getHistoricalProcessExitReasons(
        packageName: String?,
        pid: Int,
        maxNum: Int,
        userId: Int,
    ): ParceledListSlice<ApplicationExitInfo> = ParceledListSlice.emptyList()

    /**
     * O que o app quer ver no registro da saída deste processo. Como não há registro, ninguém o lê; o
     * limite de tamanho é o do Android.
     */
    override fun setProcessStateSummary(state: ByteArray?) = require((state?.size ?: 0) <= MAIOR_RESUMO) { "Data size is too large" }

    /** O processo está sempre em primeiro plano: a Activity só deixa de estar retomada para terminar. */
    override fun getMyMemoryState(outInfo: ActivityManager.RunningAppProcessInfo) {
        outInfo.pid = Process.myPid()
        outInfo.uid = Process.myUid()
        outInfo.importance = ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
        outInfo.processState = ActivityManager.PROCESS_STATE_TOP
        outInfo.isFocused = true
    }

    /**
     * A thread que desenha, que o ActivityManagerService põe à frente das outras do sistema enquanto o
     * app está na tela. No Runtime a prioridade de cada thread é a que o próprio app pede, e não há
     * outro app com quem disputar: nada muda.
     */
    override fun setRenderThread(tid: Int) = Unit

    companion object {
        const val NOME = "activity"

        /** O do ProcessList num aparelho arm64: com menos que isso, ele encerra os apps em cache. */
        private const val LIMIAR_DE_MEMORIA = 216L * 1024 * 1024

        /** MAX_STATE_DATA_SIZE do ActivityManagerService, em bytes. */
        private const val MAIOR_RESUMO = 128
        private const val PACOTE_DAS_CONFIGURACOES = "com.android.providers.settings"
    }
}
