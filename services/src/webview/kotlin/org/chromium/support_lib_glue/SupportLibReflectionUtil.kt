// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

@file:Suppress("ktlint:standard:package-name", "PackageName")

package org.chromium.support_lib_glue

import apkruntime.webview.PonteDoAndroidX
import java.lang.reflect.InvocationHandler

/**
 * O nome que o androidx.webkit procura no carregador do provider (WebViewGlueCommunicator). Sem esta
 * classe ele trataria o WebView como um sem nenhum recurso.
 */
object SupportLibReflectionUtil {
    @JvmStatic
    fun createWebViewProviderFactory(): InvocationHandler = PonteDoAndroidX.fabrica
}
