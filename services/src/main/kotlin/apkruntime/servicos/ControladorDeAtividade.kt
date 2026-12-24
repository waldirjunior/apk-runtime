// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.ActivityManager
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.os.IBinder
import android.view.Display
import android.window.SizeConfigurationBuckets
import apkruntime.servicos.gerado.IActivityClientControllerNaoAtendido

/**
 * O controlador das Activities do app (IActivityClientController, Degrau B, B.6), que o
 * ActivityTaskManagerService entrega a cada Activity lançada e pelo qual o ActivityThread avisa as
 * etapas do ciclo de vida e pergunta pela tarefa. Conhece as Activities que o gerente de tarefas
 * lançou, pela ficha. Os demais métodos falham com o nome, pela classe gerada.
 */
class ControladorDeAtividade(
    private val terminar: (IBinder) -> Unit,
    private val aoDestruirAUltima: () -> Unit,
) : IActivityClientControllerNaoAtendido() {
    private val atividades = linkedMapOf<IBinder, ActivityInfo>()
    private val descricoes = mutableMapOf<IBinder, ActivityManager.TaskDescription>()
    private val tamanhos = mutableMapOf<IBinder, SizeConfigurationBuckets?>()
    private val estados = mutableMapOf<IBinder, Estado>()
    private val configuracoes = mutableMapOf<IBinder, Configuration>()

    /** O que o ActivityThread já avisou de cada Activity, como o ActivityRecord guarda. */
    enum class Estado { LANCADA, RETOMADA, OCIOSA, TERMINANDO, PAUSADA }

    @Synchronized
    fun registrar(
        ficha: IBinder,
        informacoes: ActivityInfo,
        configuracao: Configuration,
    ) {
        configuracoes[ficha] = Configuration(configuracao)
        check(atividades.putIfAbsent(ficha, informacoes) == null) { "Activity já registrada" }
        estados[ficha] = Estado.LANCADA
    }

    @Synchronized
    fun estado(ficha: IBinder): Estado? = estados[ficha]

    /** As fichas das Activities lançadas, na ordem do lançamento. */
    @Synchronized
    fun fichas(): List<IBinder> = atividades.keys.toList()

    private fun conhecida(
        ficha: IBinder,
        metodo: String,
    ) {
        if (ficha !in atividades) throw NaoAtendido.falha("android.app.IActivityClientController", "$metodo de Activity desconhecida")
    }

    /** Os limites de tamanho em que a Activity pede para ser recriada, que o ActivityRecord guarda. */
    @Synchronized
    override fun reportSizeConfigurations(
        token: IBinder,
        sizeConfigurations: SizeConfigurationBuckets?,
    ) {
        conhecida(token, "reportSizeConfigurations")
        tamanhos[token] = sizeConfigurations
    }

    @Synchronized
    fun configuracoesDeTamanho(ficha: IBinder): SizeConfigurationBuckets? = tamanhos[ficha]

    /**
     * Passa a Activity para a configuração nova e devolve as mudanças que ela não trata, e que por
     * isso a recriam; 0 se ela só recebe o aviso. A regra é a do ActivityRecord: uma mudança de
     * tamanho que não cruza nenhum limite dos recursos do app não conta, nem as que a Activity
     * declara em android:configChanges.
     */
    @Synchronized
    fun mudarConfiguracao(
        ficha: IBinder,
        nova: Configuration,
    ): Int {
        conhecida(ficha, "configuração")
        val anterior = checkNotNull(configuracoes.put(ficha, Configuration(nova)))
        val mudancas = SizeConfigurationBuckets.filterDiff(anterior.diff(nova), anterior, nova, tamanhos[ficha])
        val naoRecriam = ActivityInfo.CONFIG_WINDOW_CONFIGURATION or checkNotNull(atividades[ficha]).realConfigChanged
        return mudancas and naoRecriam.inv()
    }

    /** A Activity recriada pela mudança de configuração voltou. */
    @Synchronized
    override fun activityRelaunched(token: IBinder) = conhecida(token, "activityRelaunched")

    @Synchronized
    override fun activityResumed(
        token: IBinder,
        handleSplashScreenExit: Boolean,
    ) {
        conhecida(token, "activityResumed")
        estados[token] = Estado.RETOMADA
    }

    /** A Activity retomada terminou o trabalho do início e a fila da thread principal esvaziou. */
    @Synchronized
    override fun activityIdle(
        token: IBinder,
        config: Configuration?,
        stopProfiling: Boolean,
    ) {
        conhecida(token, "activityIdle")
        estados[token] = Estado.OCIOSA
    }

    /** Marca a Activity como terminando; falso se ela já estava, ou se não existe mais. */
    @Synchronized
    fun comecarATerminar(ficha: IBinder): Boolean {
        val estado = estados[ficha] ?: return false
        if (estado == Estado.TERMINANDO || estado == Estado.PAUSADA) return false
        estados[ficha] = Estado.TERMINANDO
        return true
    }

    /**
     * A própria Activity pediu para terminar (Activity.finish, o voltar). O resultado iria a quem a
     * lançou, e o Runtime só tem a de entrada, lançada por ele. Se ela já estava terminando, a
     * resposta é verdadeira, como a do ActivityClientController do Android.
     */
    override fun finishActivity(
        token: IBinder,
        code: Int,
        data: Intent?,
        finishTask: Int,
    ): Boolean {
        synchronized(this) { conhecida(token, "finishActivity") }
        terminar(token)
        return true
    }

    @Synchronized
    override fun activityPaused(token: IBinder) {
        conhecida(token, "activityPaused")
        if (estados[token] == Estado.TERMINANDO) estados[token] = Estado.PAUSADA
    }

    /** A Activity terminou: onDestroy já rodou e a janela dela saiu. */
    override fun activityDestroyed(token: IBinder) {
        val ultima =
            synchronized(this) {
                conhecida(token, "activityDestroyed")
                atividades -= token
                estados -= token
                atividades.isEmpty()
            }
        if (ultima) aoDestruirAUltima()
    }

    @Synchronized
    fun atividade(ficha: IBinder): ActivityInfo? = atividades[ficha]

    /**
     * A descrição da tarefa (rótulo, ícone, cores) que a Activity pede para a lista de tarefas e a
     * moldura da janela, guardada por Activity. A cor de fundo é a que o Android mostra na área da
     * janela que o app ainda não desenhou, e vai à janela do hospedeiro.
     */
    @Synchronized
    override fun setTaskDescription(
        token: IBinder,
        values: ActivityManager.TaskDescription,
    ) {
        conhecida(token, "setTaskDescription")
        descricoes[token] = ActivityManager.TaskDescription(values)
        if (Hospedeiro.tela != null && values.backgroundColor != 0) Hospedeiro.definirFundo(values.backgroundColor)
    }

    @Synchronized
    fun descricaoDaTarefa(ficha: IBinder): ActivityManager.TaskDescription? = descricoes[ficha]

    /** O display da Activity: o único do Runtime; ficha desconhecida, display inválido. */
    override fun getDisplayId(token: IBinder): Int = if (atividade(token) != null) Display.DEFAULT_DISPLAY else Display.INVALID_DISPLAY
}
