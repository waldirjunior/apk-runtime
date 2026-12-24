// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.Application
import android.graphics.Bitmap
import android.os.Bundle
import android.view.View
import java.lang.reflect.Proxy
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit

/**
 * O que a janela recebeu no marcador "primeiro quadro" do rn-template, para conferir por imagem que
 * ele é o da tela do React Native, e não um dos que saem antes, só com o fundo. Usa os mesmos avisos
 * que a MainActivity do app: o título entra na janela, e o quadro seguinte é entregue.
 */
class PrimeiroQuadroDoReactNative {
    /** O quadro, e quantos a janela tinha recebido com ele. */
    class Visto(
        val quadro: Bitmap,
        val numero: Long,
    )

    private val visto = CompletableFuture<Visto>()

    fun esperar(): Visto = visto.get(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)

    /** Antes de a Activity montar a tela: o aviso vem uma vez só. */
    fun observar(aplicacao: Application) {
        aplicacao.registerActivityLifecycleCallbacks(
            object : Application.ActivityLifecycleCallbacks {
                override fun onActivityPreCreated(
                    atividade: Activity,
                    estado: Bundle?,
                ) = observar(atividade)

                override fun onActivityCreated(
                    atividade: Activity,
                    estado: Bundle?,
                ) = Unit

                override fun onActivityStarted(atividade: Activity) = Unit

                override fun onActivityResumed(atividade: Activity) = Unit

                override fun onActivityPaused(atividade: Activity) = Unit

                override fun onActivityStopped(atividade: Activity) = Unit

                override fun onActivitySaveInstanceState(
                    atividade: Activity,
                    estado: Bundle,
                ) = Unit

                override fun onActivityDestroyed(atividade: Activity) = Unit
            },
        )
    }

    private fun observar(atividade: Activity) {
        val doApp = atividade.classLoader
        val buscador = doApp.loadClass("com.facebook.react.uimanager.util.ReactFindViewUtil")
        val ouvinte = doApp.loadClass("com.facebook.react.uimanager.util.ReactFindViewUtil\$OnViewFoundListener")
        val aoAchar =
            Proxy.newProxyInstance(doApp, arrayOf(ouvinte)) { eu, metodo, argumentos ->
                when (metodo.name) {
                    "getNativeId" -> "titulo"
                    "onViewFound" -> guardarAoEntrar(argumentos[0] as View)
                    "equals" -> eu === argumentos[0]
                    "hashCode" -> System.identityHashCode(eu)
                    else -> "PrimeiroQuadroDoReactNative"
                }
            }
        buscador.getMethod("addViewListener", ouvinte).invoke(null, aoAchar)
    }

    private fun guardarAoEntrar(titulo: View) {
        titulo.addOnAttachStateChangeListener(
            object : View.OnAttachStateChangeListener {
                override fun onViewAttachedToWindow(vista: View) {
                    vista.removeOnAttachStateChangeListener(this)
                    vista.viewTreeObserver.registerFrameCommitCallback {
                        visto.complete(Visto(checkNotNull(Hospedeiro.ultimoQuadro()), Hospedeiro.quadrosEntregues()))
                    }
                }

                override fun onViewDetachedFromWindow(vista: View) = Unit
            },
        )
    }
}
