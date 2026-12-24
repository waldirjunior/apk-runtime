// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O Kotlin do app do Degrau 2, compilado contra a API pública do Android 36, com o SoLoader na versão
// que o React Native 0.88 usa (gradle/libs.versions.toml do projeto, na tag v0.88.1).
// scripts/compilar-hello-jni passa os caminhos, compila as bibliotecas nativas e monta o APK.
plugins {
    kotlin("jvm") version "2.5.0"
}

layout.buildDirectory.set(rootDir.resolve("../../saida/apps/hello-jni/build"))

kotlin {
    jvmToolchain(17)
}

dependencyLocking {
    lockAllConfigurations()
}

sourceSets.main {
    java.srcDir(providers.gradleProperty("fontesGeradas"))
}

// O SoLoader é publicado como AAR; o código dele é o classes.jar de dentro.
val soloader = configurations.create("soloader")
val versaoDoSoloader = "0.12.1"

val classesDoSoloader =
    tasks.register<Sync>("classesDoSoloader") {
        from({ zipTree(soloader.singleFile) }) {
            include("classes.jar")
            rename { "soloader-$versaoDoSoloader.jar" }
        }
        into(layout.buildDirectory.dir("soloader"))
    }

dependencies {
    soloader("com.facebook.soloader:soloader:$versaoDoSoloader@aar")
    implementation(files(classesDoSoloader.map { it.destinationDir.resolve("soloader-$versaoDoSoloader.jar") }))
    implementation("com.facebook.soloader:annotation:$versaoDoSoloader")
    implementation("com.facebook.soloader:nativeloader:$versaoDoSoloader")
    compileOnly(files(providers.gradleProperty("androidJar")))
}

tasks.register<Sync>("classesParaOApk") {
    from(tasks.jar)
    from(configurations.runtimeClasspath)
    into(layout.buildDirectory.dir("apk"))
}
