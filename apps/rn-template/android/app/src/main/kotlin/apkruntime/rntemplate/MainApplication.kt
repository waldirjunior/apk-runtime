// SPDX-License-Identifier: MIT
// Adapted from the React Native template (react-native-community/template)
// and modified by the APK Runtime project; see third_party/react-native-template/LICENSE.

package apkruntime.rntemplate

import android.app.Application
import android.util.Log
import com.facebook.react.PackageList
import com.facebook.react.ReactApplication
import com.facebook.react.ReactHost
import com.facebook.react.ReactNativeApplicationEntryPoint.loadReactNative
import com.facebook.react.defaults.DefaultReactHost.getDefaultReactHost

class MainApplication :
    Application(),
    ReactApplication {
    override val reactHost: ReactHost by lazy {
        getDefaultReactHost(context = applicationContext, packageList = PackageList(this).packages)
    }

    override fun onCreate() {
        super.onCreate()
        loadReactNative(this)
        Log.i(MARCADOR, "MainApplication.onCreate: fim")
    }

    companion object {
        const val MARCADOR = "RnTemplate"
    }
}
