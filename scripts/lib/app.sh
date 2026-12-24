# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# Compila um app Kotlin de apps/ em APK com as ferramentas direto (decisão de 2026-12-19): aapt2 do
# build-tools para recursos e manifesto, o Gradle com o plugin Kotlin para o código, e o DEX, a montagem
# e a assinatura de scripts/lib/apk.sh. Tudo por `limitado`. Quem usa carrega antes
# scripts/lib/ambiente.sh.

# shellcheck source=scripts/lib/apk.sh
source "$RAIZ/scripts/lib/apk.sh"

ANDROID_JAR="$ANDROID_HOME/platforms/android-36/android.jar"
VERSAO=(--min-sdk-version 26 --target-sdk-version 36 --version-code 1 --version-name 1.0)

# compilar_app NOME: apps/NOME em saida/apps/NOME/, assinado em NOME.apk e antes de assinar em
# NOME-sem-assinatura.apk. Deixa APP, DESTINO e TRABALHO, com os recursos compilados e o DEX; quem
# chama apaga TRABALHO.
compilar_app() {
  local nome=$1 arquivos=()
  APP="$RAIZ/apps/$nome"
  DESTINO="$SAIDA/apps/$nome"
  TRABALHO="$DESTINO/trabalho"
  [[ -f $ANDROID_JAR ]] || falha "android.jar da API 36 ausente em $ANDROID_JAR"
  rm -rf "$DESTINO/build/apk" "$TRABALHO" "$DESTINO"/*.apk "$DESTINO"/*.idsig
  mkdir -p "$TRABALHO/gerado" "$TRABALHO/dex"
  [[ ! -d $APP/assets ]] || arquivos=(-A "$APP/assets")

  etapa "$nome: aapt2"
  limitado "$ANDROID_BUILD_TOOLS/aapt2" compile --dir "$APP/res" -o "$TRABALHO/recursos.zip"
  limitado "$ANDROID_BUILD_TOOLS/aapt2" link -I "$ANDROID_JAR" --manifest "$APP/AndroidManifest.xml" \
    ${arquivos[@]+"${arquivos[@]}"} --java "$TRABALHO/gerado" "${VERSAO[@]}" \
    -o "$TRABALHO/recursos.apk" "$TRABALHO/recursos.zip"

  etapa "$nome: Kotlin (Gradle)"
  limitado gradle --project-dir "$APP" --project-cache-dir "$DESTINO/gradle" --no-daemon \
    --max-workers="$THREADS_JVM" --console=plain --warning-mode="$AVISOS_DO_GRADLE" --quiet \
    -PfontesGeradas="$TRABALHO/gerado" -PandroidJar="$ANDROID_JAR" classesParaOApk

  etapa "$nome: d8"
  para_dex "$TRABALHO/dex" 26 "$ANDROID_JAR" "$DESTINO/build/apk"/*.jar

  etapa "$nome: APK"
  montar_apk "$TRABALHO/recursos.apk" "$DESTINO/$nome-sem-assinatura.apk" "$TRABALHO/dex"
  assinar_apk "$DESTINO/$nome-sem-assinatura.apk" "$DESTINO/$nome.apk"
}
