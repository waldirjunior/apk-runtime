// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.hello

import android.app.Application
import android.util.Log

/** O Application do app do Degrau B: o marcador de Application.onCreate (meta B.5). */
class HelloApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        Log.i(TAG, "Application.onCreate")
    }

    companion object {
        const val TAG = "HelloKotlin"
    }
}
