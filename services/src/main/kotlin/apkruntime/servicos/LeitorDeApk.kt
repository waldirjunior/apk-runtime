// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.content.pm.PackageParser
import android.content.res.ApkAssets
import android.content.res.AssetManager
import android.content.res.Configuration
import android.content.res.Resources
import android.content.res.XmlResourceParser
import android.util.DisplayMetrics
import android.util.TypedValue
import org.xmlpull.v1.XmlPullParser
import java.io.File

/**
 * O APK lido para o framework (Degrau B, B.4): manifesto, assinatura, recursos e o caminho das
 * classes, pelo analisador de pacote e pelo AssetManager do próprio framework, sem leitor próprio.
 */
@Suppress("DEPRECATION")
class ApkLido(
    val arquivo: File,
    val pacote: String,
    val codigoDaVersao: Long,
    val nomeDaVersao: String?,
    /** A Activity com o filtro MAIN e LAUNCHER, ou nulo se o APK não tem. */
    val atividadeDeEntrada: String?,
    val aplicacao: ApplicationInfo,
    /** O pacote como o analisador do framework o leu, de onde saem PackageInfo e ApplicationInfo. */
    val analisado: PackageParser.Package,
    /** As permissões que o manifesto pede (uses-permission) e a decisão sobre cada uma. */
    val permissoes: PermissoesDoApp,
    /** Os recursos do APK sobre os do sistema, na configuração padrão. */
    val recursos: Resources,
    /** As propriedades que o manifesto dá à aplicação (property dentro de application). */
    val propriedades: List<PackageManager.Property>,
) {
    /** Um componente do manifesto que aceita uma intenção, com o filtro que casou, se ela não diz o nome. */
    class Aceite<T>(
        val componente: T,
        val filtro: PackageParser.IntentInfo?,
        val grau: Int,
    )

    /**
     * Os componentes que aceitam a intenção, pelo nome, se ela o diz, ou pelos filtros do manifesto, do
     * mais prioritário ao menos. Nenhum, se ela é de outro pacote: o Runtime só tem o do app.
     */
    fun <T : PackageParser.Component<out PackageParser.IntentInfo>> queAceitam(
        todos: List<T>,
        intencao: Intent,
        tipo: String?,
    ): List<Aceite<T>> {
        val destino = intencao.component?.packageName ?: intencao.`package`
        if (destino != null && destino != pacote) return emptyList()
        if (intencao.component != null) return todos.filter { it.componentName == intencao.component }.map { Aceite(it, null, 0) }
        return todos
            .mapNotNull { componente ->
                componente.intents
                    .map {
                        Aceite(componente, it, it.match(intencao.action, tipo, intencao.scheme, intencao.data, intencao.categories, pacote))
                    }.filter { it.grau >= 0 }
                    .maxByOrNull { it.filtro!!.priority }
            }.sortedByDescending { it.filtro!!.priority }
    }
}

/** APK que o Runtime recusa, com o motivo. */
class ApkInvalido(
    arquivo: File,
    motivo: String,
    causa: Throwable? = null,
) : IllegalArgumentException("APK inválido: $arquivo: $motivo", causa)

object LeitorDeApk {
    /** Lê o APK e confere a assinatura; os recursos do sistema precisam estar instalados. */
    @Suppress("DEPRECATION")
    fun ler(arquivo: File): ApkLido {
        if (!arquivo.isFile) throw ApkInvalido(arquivo, "arquivo não existe")
        val pacote =
            try {
                PackageParser().parsePackage(arquivo, 0).also { PackageParser.collectCertificates(it, true) }
            } catch (e: PackageParser.PackageParserException) {
                throw ApkInvalido(arquivo, e.message ?: "erro ${e.error}", e)
            }
        val assinaturas = pacote.mSigningDetails.signatures
        if (assinaturas.isNullOrEmpty()) throw ApkInvalido(arquivo, "sem assinatura")
        val aplicacao = pacote.applicationInfo
        aplicacao.sourceDir = arquivo.path
        aplicacao.publicSourceDir = arquivo.path
        val apkAssets = ApkAssets.loadFromPath(arquivo.path)
        val assets = AssetManager.Builder().addApkAssets(apkAssets).build()
        val metricas = DisplayMetrics().apply { setToDefaults() }
        val recursos = Resources(assets, metricas, Configuration().apply { setToDefaults() })
        return ApkLido(
            arquivo = arquivo,
            pacote = pacote.packageName,
            codigoDaVersao = pacote.longVersionCode,
            nomeDaVersao = pacote.mVersionName,
            atividadeDeEntrada = pacote.activities.firstOrNull { atividade -> atividade.intents.any(::eDeEntrada) }?.className,
            aplicacao = aplicacao,
            analisado = pacote,
            permissoes =
                PermissoesDoApp(
                    pacote.requestedPermissions.toSet(),
                    pacote.permissions.map { it.info.name }.toSet(),
                    AssetManager.getSystem(),
                ),
            recursos = recursos,
            propriedades =
                assets.openXmlResourceParser("AndroidManifest.xml").use {
                    propriedadesDaAplicacao(it, recursos, pacote.packageName)
                },
        )
    }

    /** O PackageParser do framework não lê as propriedades, que são do analisador do system_server. */
    private fun propriedadesDaAplicacao(
        manifesto: XmlResourceParser,
        recursos: Resources,
        pacote: String,
    ): List<PackageManager.Property> {
        val lidas = mutableListOf<PackageManager.Property>()
        while (manifesto.next() != XmlPullParser.END_DOCUMENT) {
            if (manifesto.eventType != XmlPullParser.START_TAG) continue
            if (manifesto.depth != PROFUNDIDADE_DA_PROPRIEDADE || manifesto.name != "property") continue
            lidas += propriedade(manifesto, recursos, pacote)
        }
        return lidas
    }

    private fun propriedade(
        manifesto: XmlResourceParser,
        recursos: Resources,
        pacote: String,
    ): PackageManager.Property {
        // Em ordem crescente de id, como o obtainAttributes pede.
        val atributos = intArrayOf(android.R.attr.name, android.R.attr.value, android.R.attr.resource)
        return recursos.obtainAttributes(manifesto, atributos).use { lidos ->
            val nome = checkNotNull(lidos.getNonResourceString(0)) { "propriedade sem nome" }
            val recurso = lidos.getResourceId(2, 0)
            if (recurso != 0) return PackageManager.Property(nome, recurso, true, pacote, null)
            val valor = checkNotNull(lidos.peekValue(1)) { "propriedade $nome sem valor" }
            when (valor.type) {
                TypedValue.TYPE_INT_BOOLEAN -> PackageManager.Property(nome, valor.data != 0, pacote, null)
                TypedValue.TYPE_FLOAT -> PackageManager.Property(nome, valor.float, pacote, null)
                in TypedValue.TYPE_FIRST_INT..TypedValue.TYPE_LAST_INT -> PackageManager.Property(nome, valor.data, false, pacote, null)
                else -> PackageManager.Property(nome, valor.coerceToString().toString(), pacote, null)
            }
        }
    }

    /** manifest, application, property. */
    private const val PROFUNDIDADE_DA_PROPRIEDADE = 3

    private fun eDeEntrada(filtro: PackageParser.IntentInfo): Boolean =
        filtro.hasAction(Intent.ACTION_MAIN) && filtro.hasCategory(Intent.CATEGORY_LAUNCHER)
}
