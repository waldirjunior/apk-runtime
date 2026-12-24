// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O Kotlin do app do Degrau 4, compilado contra a API pública do Android 36 e com o R que o aapt2
// gera ao ligar os recursos. scripts/compilar-hello-webview passa os dois caminhos e monta o APK.
plugins {
    kotlin("jvm") version "2.5.0"
}

layout.buildDirectory.set(rootDir.resolve("../../saida/apps/hello-webview/build"))

kotlin {
    jvmToolchain(17)
}

dependencyLocking {
    lockAllConfigurations()
}

sourceSets.main {
    java.srcDir(providers.gradleProperty("fontesGeradas"))
}

// Um AAR é um zip com o classes.jar dentro. O androidx.webkit só usa em anotações o resto do que declara.
val aar: Configuration = configurations.create("aar") { isTransitive = false }
val classesDosAar =
    tasks.register<Sync>("classesDosAar") {
        from({ aar.map { zipTree(it).matching { include("classes.jar") } } })
        into(layout.buildDirectory.dir("aar"))
        rename { "androidx-webkit.jar" }
    }

dependencies {
    compileOnly(files(providers.gradleProperty("androidJar")))
    compileOnly("org.jspecify:jspecify:1.0.0")
    aar("androidx.webkit:webkit:1.14.0@aar")
    implementation(files(classesDosAar.map { it.destinationDir.resolve("androidx-webkit.jar") }))
}

tasks.register<Sync>("classesParaOApk") {
    from(tasks.jar)
    from(configurations.runtimeClasspath)
    into(layout.buildDirectory.dir("apk"))
}
