// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

plugins {
    kotlin("jvm") version "2.5.0"
}

layout.buildDirectory.set(rootDir.resolve("../saida/services/build"))

kotlin {
    jvmToolchain(17)
}

dependencyLocking {
    lockAllConfigurations()
}

// O framework do Android 16 convertido na B.1 (scripts/compilar-framework): a API que os serviços
// falsos implementam e chamam, inclusive a oculta (IServiceManager, ServiceManager), e o XmlPull
// do libcore, que o framework não traz. Só para compilar; dentro do Runtime os dois vêm do boot
// classpath.
val framework = files("../saida/art/framework/classes.jar", "../saida/art/boot-classpath/jar/core-libart.jar")

// As classes base dos serviços falsos, geradas do framework: todo método falha com o nome do serviço
// e do método, e o serviço falso sobrescreve só o que atende.
val naoAtendidos = layout.buildDirectory.dir("gerado/nao-atendidos")
val gerarNaoAtendidos =
    tasks.register<Exec>("gerarNaoAtendidos") {
        val gerador = file("../compilacao/ferramentas/nao_atendidos.py")
        val lista = file("interfaces-dos-servicos-falsos.txt")
        inputs.files(gerador, file("../compilacao/ferramentas/arquivo_de_classe.py"), lista, framework)
        outputs.dir(naoAtendidos)
        commandLine("python3", "-B", gerador, framework.first(), lista, naoAtendidos.get().asFile)
    }

// As classes base do provider de android.webkit, do mesmo gerador.
val naoAtendidosDoWebView = layout.buildDirectory.dir("gerado/nao-atendidos-do-webview")
val gerarNaoAtendidosDoWebView =
    tasks.register<Exec>("gerarNaoAtendidosDoWebView") {
        val gerador = file("../compilacao/ferramentas/nao_atendidos.py")
        val lista = file("interfaces-do-webview.txt")
        inputs.files(gerador, file("../compilacao/ferramentas/arquivo_de_classe.py"), lista, framework)
        outputs.dir(naoAtendidosDoWebView)
        commandLine(
            "python3",
            "-B",
            gerador,
            framework.first(),
            lista,
            naoAtendidosDoWebView.get().asFile,
            "apkruntime.webview.gerado",
        )
    }

sourceSets.main {
    java.srcDir(files(naoAtendidos).builtBy(gerarNaoAtendidos))
}

// O javac 17 não lê os arquivos de classe do framework (versão 65 do Java 21); o Java gerado compila
// com o javac 21, para a mesma versão 17 do Kotlin.
tasks.withType<JavaCompile>().configureEach {
    javaCompiler = javaToolchains.compilerFor { languageVersion = JavaLanguageVersion.of(21) }
    options.release = 17
}

// O provider de android.webkit (Degrau 4), num jar próprio, que só o app com WebView carrega.
val webview: SourceSet =
    sourceSets.create("webview") {
        java.srcDir(files(naoAtendidosDoWebView).builtBy(gerarNaoAtendidosDoWebView))
        compileClasspath += sourceSets.main.get().output + sourceSets.main.get().compileClasspath
        compileClasspath += files("../saida/art/boot-classpath/jar/core-icu4j.jar")
    }
sourceSets.test {
    compileClasspath += webview.output + framework
    runtimeClasspath += webview.output
}
// O teste vê o que é interno do provider, como o do conjunto principal.
kotlin.target.compilations.named("test") { associateWith(kotlin.target.compilations.getByName("webview")) }

// Código que só roda dentro do Runtime, sobre o framework: os testes de contrato dos serviços
// falsos, rodados no ART por scripts/teste_servicos.py.
val testeNoRuntime: SourceSet =
    sourceSets.create("testeNoRuntime") {
        compileClasspath += sourceSets.main.get().output + sourceSets.main.get().compileClasspath
        compileClasspath += files("../saida/art/boot-classpath/jar/core-icu4j.jar")
        runtimeClasspath += output + compileClasspath
    }

dependencies {
    compileOnly(framework)
    testImplementation(kotlin("test-testng"))
    testImplementation("org.testng:testng:7.12.0")
}

tasks.test {
    useTestNG()
}

// Os jars de classes que vão para o DEX do Runtime: os serviços, os testes que rodam no Runtime e o
// que eles precisam em tempo de execução (o kotlin-stdlib), sem o framework.
val jarDosTestesNoRuntime =
    tasks.register<Jar>("jarDosTestesNoRuntime") {
        archiveClassifier.set("teste-no-runtime")
        from(testeNoRuntime.output)
    }

val jarDoWebView =
    tasks.register<Jar>("jarDoWebView") {
        archiveClassifier.set("webview")
        from(webview.output)
    }

tasks.register<Sync>("classesParaORuntime") {
    from(tasks.jar)
    from(jarDoWebView)
    from(jarDosTestesNoRuntime)
    from(configurations.runtimeClasspath)
    into(layout.buildDirectory.dir("runtime"))
}
