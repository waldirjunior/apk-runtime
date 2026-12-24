// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O Kotlin do app de rede do Degrau 6, compilado contra a API pública do Android 36, com o OkHttp na
// versão que o React Native 0.88 põe no Orca Mobile. scripts/compilar-hello-rede passa os dois
// caminhos e monta o APK.
plugins {
    kotlin("jvm") version "2.5.0"
}

layout.buildDirectory.set(rootDir.resolve("../../saida/apps/hello-rede/build"))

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
    implementation("com.squareup.okhttp3:okhttp:4.9.2")
    compileOnly(files(providers.gradleProperty("androidJar")))
}

tasks.register<Sync>("classesParaOApk") {
    from(tasks.jar)
    from(configurations.runtimeClasspath)
    into(layout.buildDirectory.dir("apk"))
}
