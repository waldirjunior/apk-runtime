// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hellojni

import android.app.Application
import com.facebook.soloader.SoLoader

/** O Application do app do Degrau 2: inicia o SoLoader, como faz o do React Native. */
class HelloJniApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        SoLoader.init(this, 0)
    }
}
