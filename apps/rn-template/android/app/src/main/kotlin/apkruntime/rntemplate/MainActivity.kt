// SPDX-License-Identifier: MIT
// Adapted from the React Native template (react-native-community/template)
// and modified by the APK Runtime project; see third_party/react-native-template/LICENSE.

package apkruntime.rntemplate

import android.os.Bundle
import android.util.Log
import android.view.View
import com.facebook.react.ReactActivity
import com.facebook.react.ReactActivityDelegate
import com.facebook.react.defaults.DefaultNewArchitectureEntryPoint.fabricEnabled
import com.facebook.react.defaults.DefaultReactActivityDelegate
import com.facebook.react.uimanager.util.ReactFindViewUtil

class MainActivity : ReactActivity() {
    // O CONTENT_APPEARED do React Native não serve de marcador: ele sai com a raiz ainda vazia, porque o
    // SafeAreaProvider só monta os filhos depois de saber as margens. O primeiro quadro é o que sai com o
    // título já na janela.
    private val titulo =
        object : ReactFindViewUtil.OnViewFoundListener {
            override fun getNativeId(): String = "titulo"

            override fun onViewFound(view: View) {
                view.addOnAttachStateChangeListener(
                    object : View.OnAttachStateChangeListener {
                        override fun onViewAttachedToWindow(view: View) {
                            view.removeOnAttachStateChangeListener(this)
                            view.viewTreeObserver.registerFrameCommitCallback {
                                Log.i(MainApplication.MARCADOR, "primeiro quadro")
                            }
                        }

                        override fun onViewDetachedFromWindow(view: View) = Unit
                    },
                )
            }
        }

    override fun getMainComponentName(): String = "RnTemplate"

    override fun createReactActivityDelegate(): ReactActivityDelegate = DefaultReactActivityDelegate(this, mainComponentName, fabricEnabled)

    override fun onCreate(savedInstanceState: Bundle?) {
        ReactFindViewUtil.addViewListener(titulo)
        super.onCreate(savedInstanceState)
    }

    override fun onDestroy() {
        super.onDestroy()
        ReactFindViewUtil.removeViewListener(titulo)
    }
}
