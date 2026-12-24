// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ComponentName
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.pm.InstallSourceInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.content.pm.PackageParser
import android.content.pm.ParceledListSlice
import android.content.pm.ProviderInfo
import android.content.pm.ResolveInfo
import android.content.pm.ServiceInfo
import android.content.pm.pkg.FrameworkPackageUserState
import android.util.Xml
import apkruntime.servicos.gerado.IPackageManagerNaoAtendido
import org.xmlpull.v1.XmlPullParser
import java.io.File

/**
 * O gerente de pacotes falso (serviço "package", Degrau B, B.5), no lugar do PackageManagerService
 * do system_server. O Runtime tem um pacote só, o da Instalação, lido do APK: o uid dele tem esse
 * pacote, e nenhum outro uid tem pacote. Os recursos do sistema (features) são os que os XML de
 * permissões do sistema declaram ($ANDROID_ROOT/etc/permissions), lidos como o SystemConfig do
 * system_server os lê. Os demais métodos falham com o nome, pela classe gerada.
 */
@Suppress("DEPRECATION")
class ServicoDePacotes(
    private val apk: ApkLido,
    private val permissoesDoSistema: File,
) : IPackageManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    private val aplicacao: ApplicationInfo = apk.aplicacao
    private val recursos: Map<String, Int> by lazy { lerRecursos() }

    override fun getPackagesForUid(uid: Int): Array<String>? = if (uid == aplicacao.uid) arrayOf(aplicacao.packageName) else null

    /**
     * A aplicação do pacote da Instalação, no usuário 0, o único do Runtime; outro pacote não está
     * instalado, e o serviço devolve nulo, como o PackageManagerService (o PackageManager do app
     * lança NameNotFoundException). Uma cópia, como a que cruza o binder no Android, com os meta-data
     * do manifesto só para quem os pede.
     */
    override fun getApplicationInfo(
        packageName: String,
        flags: Long,
        userId: Int,
    ): ApplicationInfo? {
        if (packageName != aplicacao.packageName || userId != 0) return null
        return ApplicationInfo(aplicacao).apply {
            if (flags and PackageManager.GET_META_DATA.toLong() != 0L) metaData = apk.analisado.mAppMetaData
        }
    }

    /**
     * O carregador de classes do app avisa os DEX que carregou, e o PackageManagerService os guarda
     * para a compilação em segundo plano (o dexopt do serviço do ART). O Runtime roda o ART só no
     * interpretador, sem compilação: não há quem use o aviso, e nada é guardado.
     */
    override fun notifyDexLoad(
        loadingPackageName: String,
        classLoaderContextMap: MutableMap<String, String>,
        loaderIsa: String,
    ) = Unit

    /**
     * O PackageInfo do pacote da Instalação, no usuário 0, montado pelo próprio analisador do
     * framework com as flags pedidas, no estado padrão do usuário (instalado, habilitado); outro
     * pacote ou usuário, nulo, como em getApplicationInfo. Sem a data da instalação, que o Runtime
     * ainda não guarda: 0.
     */
    override fun getPackageInfo(
        packageName: String,
        flags: Long,
        userId: Int,
    ): PackageInfo? {
        if (packageName != aplicacao.packageName || userId != 0) return null
        return PackageParser.generatePackageInfo(
            apk.analisado,
            null,
            flags.toInt(),
            0,
            0,
            if (flags and PackageManager.GET_PERMISSIONS.toLong() != 0L) apk.permissoes.concedidas else emptySet(),
            FrameworkPackageUserState.DEFAULT,
            userId,
        )
    }

    override fun getActivityInfo(
        className: ComponentName,
        flags: Long,
        userId: Int,
    ): ActivityInfo? =
        componente(apk.analisado.activities, className, flags, userId) { it.info.enabled }
            ?.let { PackageParser.generateActivityInfo(it, flags.toInt(), FrameworkPackageUserState.DEFAULT, userId) }

    override fun getReceiverInfo(
        className: ComponentName,
        flags: Long,
        userId: Int,
    ): ActivityInfo? =
        componente(apk.analisado.receivers, className, flags, userId) { it.info.enabled }
            ?.let { PackageParser.generateActivityInfo(it, flags.toInt(), FrameworkPackageUserState.DEFAULT, userId) }

    override fun getServiceInfo(
        className: ComponentName,
        flags: Long,
        userId: Int,
    ): ServiceInfo? =
        componente(apk.analisado.services, className, flags, userId) { it.info.enabled }
            ?.let { PackageParser.generateServiceInfo(it, flags.toInt(), FrameworkPackageUserState.DEFAULT, userId) }

    override fun getProviderInfo(
        className: ComponentName,
        flags: Long,
        userId: Int,
    ): ProviderInfo? =
        componente(apk.analisado.providers, className, flags, userId) { it.info.enabled }
            ?.let { PackageParser.generateProviderInfo(it, flags.toInt(), FrameworkPackageUserState.DEFAULT, userId) }

    /** O controlador de permissões, a quem o app entrega o pedido; o gerente de tarefas responde por ele. */
    override fun getPermissionControllerPackageName(): String = CONTROLADOR_DE_PERMISSOES

    /** Quem instalou o app: ninguém, porque o APK veio de um arquivo do usuário, e não de uma loja. */
    @Deprecated("Como no IPackageManager do Android: use getInstallSourceInfo.")
    override fun getInstallerPackageName(packageName: String): String? = null

    override fun getInstallSourceInfo(
        packageName: String,
        userId: Int,
    ): InstallSourceInfo? = if (packageName == aplicacao.packageName && userId == 0) InstallSourceInfo(null, null, null, null) else null

    /**
     * A Activity que abre com a intenção: a do app, se o manifesto a aceita, a do [NavegadorDoMac], para
     * um endereço da web, ou nula, porque o Runtime não tem outro app. Escolher entre duas de mesma
     * prioridade, que no Android abre a tela de escolha do sistema, falha com o nome.
     */
    override fun resolveIntent(
        intent: Intent,
        resolvedType: String?,
        flags: Long,
        userId: Int,
    ): ResolveInfo? {
        val soPadrao = intent.component == null && flags and PackageManager.MATCH_DEFAULT_ONLY.toLong() != 0L
        val achados =
            consultar(apk.analisado.activities, intent, resolvedType) { achado, nome ->
                achado.activityInfo = getActivityInfo(nome, flags, userId)
            }.list.filter { it.isDefault || !soPadrao }
        if (achados.size > 1 && achados[0].priority == achados[1].priority) {
            throw NaoAtendido.falha("android.content.pm.IPackageManager", "resolveIntent(mais de uma Activity)")
        }
        return achados.firstOrNull() ?: NavegadorDoMac.resolver(intent, resolvedType)
    }

    override fun queryIntentReceivers(
        intent: Intent,
        resolvedType: String?,
        flags: Long,
        userId: Int,
    ): ParceledListSlice<ResolveInfo> =
        consultar(apk.analisado.receivers, intent, resolvedType) { achado, nome ->
            achado.activityInfo = getReceiverInfo(nome, flags, userId)
        }

    override fun queryIntentContentProviders(
        intent: Intent,
        resolvedType: String?,
        flags: Long,
        userId: Int,
    ): ParceledListSlice<ResolveInfo> =
        consultar(apk.analisado.providers, intent, resolvedType) { achado, nome ->
            achado.providerInfo = getProviderInfo(nome, flags, userId)
        }

    /** Os componentes do app que aceitam a intenção; [preencher] põe o componente, ou nulo, se está desligado. */
    private fun consultar(
        todos: List<PackageParser.Component<out PackageParser.IntentInfo>>,
        intencao: Intent,
        tipo: String?,
        preencher: (ResolveInfo, ComponentName) -> Unit,
    ): ParceledListSlice<ResolveInfo> =
        ParceledListSlice(
            apk.queAceitam(todos, intencao, tipo).mapNotNull { aceite ->
                ResolveInfo()
                    .apply {
                        filter = aceite.filtro
                        match = aceite.grau
                        priority = aceite.filtro?.priority ?: 0
                        isDefault = aceite.filtro?.hasDefault ?: false
                        preencher(this, aceite.componente.componentName)
                    }.takeIf { it.activityInfo != null || it.providerInfo != null }
            },
        )

    /** O provedor de conteúdo que atende a autoridade: os do app; outra autoridade não tem provedor instalado. */
    override fun resolveContentProvider(
        name: String,
        flags: Long,
        userId: Int,
    ): ProviderInfo? =
        apk.analisado.providers
            .find {
                name in
                    it.info.authority
                        .orEmpty()
                        .split(';')
            }?.let { getProviderInfo(it.componentName, flags, userId) }

    /**
     * O componente do manifesto da Instalação, no usuário 0, ou nulo se o pacote não o tem, e o
     * PackageManager do app lança NameNotFoundException. Como o PackageManagerService, um desligado no
     * manifesto só aparece com MATCH_DISABLED_COMPONENTS.
     */
    private fun <T : PackageParser.Component<*>> componente(
        todos: List<T>,
        nome: ComponentName,
        flags: Long,
        userId: Int,
        ligado: (T) -> Boolean,
    ): T? =
        todos
            .takeIf { userId == 0 }
            ?.find { it.componentName == nome }
            ?.takeIf { ligado(it) || flags and PackageManager.MATCH_DISABLED_COMPONENTS.toLong() != 0L }

    /**
     * As propriedades com o nome, de todos os pacotes: aqui, as que a aplicação da Instalação declara.
     * As de um componente falham com o nome.
     */
    override fun queryProperty(
        propertyName: String,
        componentType: Int,
    ): ParceledListSlice<PackageManager.Property> {
        if (componentType != PackageManager.TYPE_APPLICATION) {
            throw NaoAtendido.falha("android.content.pm.IPackageManager", "queryProperty(componente do tipo $componentType)")
        }
        return ParceledListSlice(apk.propriedades.filter { it.name == propertyName })
    }

    /** O pacote do sandbox de SDK: o Runtime não tem, e o serviço devolve nulo, como sem o pacote instalado. */
    override fun getSdkSandboxPackageName(): String? = null

    /** Como o PackageManagerService: o recurso declarado, na versão pedida ou acima. */
    override fun hasSystemFeature(
        name: String,
        version: Int,
    ): Boolean = recursos[name]?.let { it >= version } ?: false

    /**
     * Como o SystemConfig: os arquivos da pasta em ordem, `feature` declara o recurso com a maior
     * versão vista (0 sem versão) e `unavailable-feature` o tira.
     */
    private fun lerRecursos(): Map<String, Int> {
        val declarados = mutableMapOf<String, Int>()
        val indisponiveis = mutableSetOf<String>()
        val arquivos = permissoesDoSistema.listFiles { arquivo -> arquivo.name.endsWith(".xml") }.orEmpty()
        for (arquivo in arquivos.sortedBy { it.name }) {
            arquivo.inputStream().use { entrada ->
                val leitor = Xml.newPullParser()
                leitor.setInput(entrada, null)
                while (leitor.next() != XmlPullParser.END_DOCUMENT) {
                    if (leitor.eventType != XmlPullParser.START_TAG) continue
                    val nome = leitor.getAttributeValue(null, "name") ?: continue
                    when (leitor.name) {
                        "feature" -> {
                            val versao = leitor.getAttributeValue(null, "version")?.toInt() ?: 0
                            declarados[nome] = maxOf(versao, declarados[nome] ?: versao)
                        }

                        "unavailable-feature" -> {
                            indisponiveis += nome
                        }
                    }
                }
            }
        }
        return declarados - indisponiveis
    }

    companion object {
        const val NOME = "package"

        /** O nome do pacote do controlador de permissões no Android. */
        const val CONTROLADOR_DE_PERMISSOES = "com.android.permissioncontroller"
    }
}
