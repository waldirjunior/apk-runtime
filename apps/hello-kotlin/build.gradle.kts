// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O Kotlin do app do Degrau B, compilado contra a API pública do Android 36 e com o R que o aapt2
// gera ao ligar os recursos. scripts/compilar-hello-kotlin passa os dois caminhos e monta o APK.
plugins {
    kotlin("jvm") version "2.5.0"
}

layout.buildDirectory.set(rootDir.resolve("../../saida/apps/hello-kotlin/build"))

kotlin {
    jvmToolchain(17)
}

dependencyLocking {
    lockAllConfigurations()
}

sourceSets.main {
    java.srcDir(providers.gradleProperty("fontesGeradas"))
}

dependencies {
    compileOnly(files(providers.gradleProperty("androidJar")))
}

tasks.register<Sync>("classesParaOApk") {
    from(tasks.jar)
    from(configurations.runtimeClasspath)
    into(layout.buildDirectory.dir("apk"))
}
