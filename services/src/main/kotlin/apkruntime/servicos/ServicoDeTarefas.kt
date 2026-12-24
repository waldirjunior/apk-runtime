// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.ActivityManager
import android.app.IActivityClientController
import android.app.IApplicationThread
import android.app.ProfilerInfo
import android.app.ResultInfo
import android.app.servertransaction.ActivityConfigurationChangeItem
import android.app.servertransaction.ActivityRelaunchItem
import android.app.servertransaction.ActivityResultItem
import android.app.servertransaction.ClientTransaction
import android.app.servertransaction.ConfigurationChangeItem
import android.app.servertransaction.DestroyActivityItem
import android.app.servertransaction.LaunchActivityItem
import android.app.servertransaction.PauseActivityItem
import android.app.servertransaction.ResumeActivityItem
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.content.pm.PackageParser
import android.content.pm.pkg.FrameworkPackageUserState
import android.content.res.Configuration
import android.os.Binder
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.LocaleList
import android.os.Looper
import android.util.Log
import android.util.MergedConfiguration
import android.window.ActivityWindowInfo
import apkruntime.servicos.NavegadorDoMac.Abertura
import apkruntime.servicos.gerado.IActivityTaskManagerNaoAtendido

/**
 * O gerente de tarefas de atividades falso (serviço "activity_task", Degrau B, B.6), no lugar do
 * ActivityTaskManagerService do system_server. O Runtime abre um app só, com uma Activity: a de
 * entrada do APK (MAIN/LAUNCHER), lançada quando o processo do app termina o bind, como o
 * ActivityTaskManagerService lança a Activity pendente de um processo que acabou de se anunciar
 * (realStartActivityLocked): uma ClientTransaction com o lançamento e o resume, entregue pelo
 * IApplicationThread. É também quem leva ao app a mudança de configuração, quando a janela muda de
 * tamanho ou de escala (Degrau 1, D1.8) ou o sistema muda de aparência (ADR 0040) ou de idioma
 * (ADR 0041), e quem termina o app pelo ciclo de vida dele, quando a janela é fechada ou quando a
 * Activity pede (D1.10); destruída a última, chama [encerrar]. Os demais métodos falham com o nome,
 * pela classe gerada.
 */
class ServicoDeTarefas(
    private val apk: ApkLido,
    configuracao: Configuration,
    private val abrirNoNavegador: (String) -> Abertura,
    private val encerrar: () -> Unit,
) : IActivityTaskManagerNaoAtendido() {
    val controlador = ControladorDeAtividade(::terminar) { Handler(Looper.getMainLooper()).post(encerrar) }

    /** A configuração do app agora. */
    @Volatile
    var configuracao: Configuration = configuracao
        private set

    /** O número da última configuração mandada a uma Activity. */
    private var sequencia = 0

    private var app: IApplicationThread? = null

    override fun getActivityClientController(): IActivityClientController = controlador

    /** Lança a Activity de entrada do APK no processo do app; o APK precisa ter uma. */
    @Suppress("DEPRECATION")
    fun lancarAtividadeDeEntrada(app: IApplicationThread) {
        val nome = checkNotNull(apk.atividadeDeEntrada) { "${apk.pacote} não tem Activity de entrada (MAIN/LAUNCHER)" }
        val atividade = apk.analisado.activities.first { it.className == nome }
        val informacoes: ActivityInfo =
            PackageParser.generateActivityInfo(atividade, 0, FrameworkPackageUserState.DEFAULT, 0)
        val intencao =
            Intent(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_LAUNCHER)
                .setComponent(ComponentName(apk.pacote, nome))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        val ficha = Binder()
        controlador.registrar(ficha, informacoes, configuracao)
        this.app = app
        val transacao = ClientTransaction(app)
        transacao.addTransactionItem(
            LaunchActivityItem(
                ficha,
                intencao,
                System.identityHashCode(ficha),
                informacoes,
                configuracao,
                Configuration.EMPTY,
                Context.DEVICE_ID_DEFAULT,
                null,
                null,
                ActivityManager.PROCESS_STATE_TOP,
                null,
                null,
                null,
                null,
                null,
                true,
                null,
                Binder(),
                controlador,
                Binder(),
                false,
                null,
                Binder(),
                ActivityWindowInfo(),
            ),
        )
        transacao.addTransactionItem(ResumeActivityItem(ficha, ActivityManager.PROCESS_STATE_TOP, true, false))
        app.scheduleTransaction(transacao)
    }

    /** A tela do app mudou de tamanho, de escala ou de aparência. */
    fun telaMudou(janelas: SessaoDeJanela) = mudarConfiguracao(janelas) { Tela.configuracao(it) }

    fun idiomasMudaram(
        idiomas: LocaleList,
        janelas: SessaoDeJanela,
    ) = mudarConfiguracao(janelas) { Configuration(it).apply { setLocales(idiomas) } }

    /**
     * Leva ao app a configuração que [nova] faz da de agora. Numa transação só, como o
     * ActivityTaskManagerService e o WindowManagerService mandam: a configuração nova do processo;
     * cada Activity avisada da mudança ou, se não a trata, recriada com o estado salvo na mesma
     * janela; e o tamanho novo das janelas.
     */
    @Synchronized
    private fun mudarConfiguracao(
        janelas: SessaoDeJanela,
        nova: (Configuration) -> Configuration,
    ) {
        configuracao = nova(configuracao)
        val app = app ?: return
        val transacao = ClientTransaction(app)
        transacao.addTransactionItem(ConfigurationChangeItem(configuracao, Context.DEVICE_ID_DEFAULT))
        for (ficha in controlador.fichas()) {
            val mudancas = controlador.mudarConfiguracao(ficha, configuracao)
            if (mudancas == 0) {
                // Sem o número, que o ActivityRecord também dá, o ActivityThread supõe que há uma
                // configuração mais nova a caminho e não avisa a Activity.
                val aviso = Configuration().apply { seq = ++sequencia }
                transacao.addTransactionItem(ActivityConfigurationChangeItem(ficha, aviso, ActivityWindowInfo()))
            } else {
                val inteira = MergedConfiguration(configuracao, Configuration.EMPTY)
                transacao.addTransactionItem(ActivityRelaunchItem(ficha, null, null, mudancas, inteira, true, ActivityWindowInfo()))
                transacao.addTransactionItem(ResumeActivityItem(ficha, false, false))
            }
        }
        janelas.mudancasDeTamanho().forEach(transacao::addTransactionItem)
        app.scheduleTransaction(transacao)
    }

    /** O fim do app pedido pela janela: termina cada Activity, ou o processo, se nenhuma foi lançada. */
    fun fechar() {
        val fichas = controlador.fichas()
        fichas.forEach(::terminar)
        if (fichas.isEmpty()) encerrar()
    }

    /**
     * Termina a Activity como o ActivityTaskManagerService: o pause avisado de que ela está
     * terminando, e a destruição, que passa antes pelo onStop.
     */
    private fun terminar(ficha: IBinder) {
        if (!controlador.comecarATerminar(ficha)) return
        val app = checkNotNull(app)
        val transacao = ClientTransaction(app)
        transacao.addTransactionItem(PauseActivityItem(ficha, true, false, false, false))
        transacao.addTransactionItem(DestroyActivityItem(ficha, true))
        app.scheduleTransaction(transacao)
    }

    /**
     * Abre uma Activity por pedido do app. O pedido de permissão, que no Android abre a tela do
     * controlador de permissões, volta na hora com a decisão de [PermissoesDoApp], como quando o
     * usuário já a tomou de vez. Um endereço da web abre no navegador do Mac, se o app está em primeiro
     * plano e o usuário acabou de agir nele; fora disso nada abre, e o app não recebe erro, como quando
     * o Android barra uma Activity aberta em segundo plano. Uma intenção que ninguém atende não é
     * resolvida, e o app recebe ActivityNotFoundException. Outra Activity do próprio app falha com o
     * nome.
     */
    override fun startActivity(
        caller: IApplicationThread?,
        callingPackage: String?,
        callingFeatureId: String?,
        intent: Intent,
        resolvedType: String?,
        resultTo: IBinder?,
        resultWho: String?,
        requestCode: Int,
        flags: Int,
        profilerInfo: ProfilerInfo?,
        options: Bundle?,
    ): Int {
        if (intent.action == PackageManager.ACTION_REQUEST_PERMISSIONS && intent.`package` == ServicoDePacotes.CONTROLADOR_DE_PERMISSOES) {
            responderPermissoes(checkNotNull(resultTo) { "pedido de permissão sem Activity" }, resultWho, requestCode, intent)
            return ActivityManager.START_SUCCESS
        }
        @Suppress("DEPRECATION")
        if (apk.queAceitam(apk.analisado.activities.filter { it.info.enabled }, intent, resolvedType).isNotEmpty()) {
            throw NaoAtendido.falha("android.app.IActivityTaskManager", "startActivity(outra Activity do app)")
        }
        NavegadorDoMac.resolver(intent, resolvedType) ?: return ActivityManager.START_INTENT_NOT_RESOLVED
        val codigo =
            when (val abertura = abrirNoNavegador(intent.dataString!!)) {
                Abertura.ABERTO -> {
                    ActivityManager.START_SUCCESS
                }

                Abertura.FORA_DA_FRENTE, Abertura.SEM_ACAO_DO_USUARIO -> {
                    Log.w(ETIQUETA, "endereço da web não aberto: $abertura")
                    ActivityManager.START_ABORTED
                }

                Abertura.ENDERECO_RECUSADO, Abertura.SEM_NAVEGADOR -> {
                    return ActivityManager.START_INTENT_NOT_RESOLVED
                }
            }
        // O navegador não devolve resultado: quem o espera recebe o cancelamento, como no Android.
        if (resultTo != null && requestCode >= 0) {
            entregarResultado(resultTo, ResultInfo(resultWho, requestCode, Activity.RESULT_CANCELED, null))
        }
        return codigo
    }

    private fun responderPermissoes(
        ficha: IBinder,
        quem: String?,
        codigo: Int,
        pedido: Intent,
    ) {
        val nomes = checkNotNull(pedido.getStringArrayExtra(PackageManager.EXTRA_REQUEST_PERMISSIONS_NAMES))
        val resposta =
            Intent(PackageManager.ACTION_REQUEST_PERMISSIONS)
                .putExtra(PackageManager.EXTRA_REQUEST_PERMISSIONS_NAMES, nomes)
                .putExtra(PackageManager.EXTRA_REQUEST_PERMISSIONS_RESULTS, nomes.map(apk.permissoes::decisao).toIntArray())
        entregarResultado(ficha, ResultInfo(quem, codigo, Activity.RESULT_OK, resposta))
    }

    private fun entregarResultado(
        ficha: IBinder,
        resultado: ResultInfo,
    ) {
        val app = checkNotNull(app)
        val transacao = ClientTransaction(app)
        transacao.addTransactionItem(ActivityResultItem(ficha, listOf(resultado)))
        app.scheduleTransaction(transacao)
    }

    /** A Activity lançada, pela ficha (token) que o ActivityThread usa nas chamadas de volta. */
    fun atividade(ficha: IBinder): ActivityInfo? = controlador.atividade(ficha)

    companion object {
        const val NOME = "activity_task"
        private const val ETIQUETA = "ServicoDeTarefas"
    }
}
