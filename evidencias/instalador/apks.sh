#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Os APKs que o Instalador não espera, feitos com as ferramentas do SDK, e o que o comando de um pacote
# pronto responde a cada um. Só mexe na PASTA. Não abre a VM: com --raiz não há Lançador.
#
#   apks.sh PASTA PACOTE
set -uo pipefail
[[ $# -eq 2 ]] || {
  echo "uso: apks.sh PASTA PACOTE" >&2
  exit 2
}
mkdir -p "$1"
PACOTE="$(cd "$2" && pwd)"
cd "$1" || exit 1
SDK="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
B="$SDK/build-tools/36.0.0"
JAR="$SDK/platforms/android-36/android.jar"
JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home}"
export JAVA_HOME
[[ -f k.jks ]] || "$JAVA_HOME/bin/keytool" -genkeypair -keystore k.jks -storepass android -keypass android \
  -alias k -keyalg RSA -keysize 2048 -validity 1000 -dname "CN=Teste" 2>/dev/null

# fazer NOME ATRIBUTOS CONTEUDO [ABI...]: um APK assinado, sem código.
fazer() {
  local n="$1" abi
  cat >"$n.xml" <<XML
<manifest xmlns:android="http://schemas.android.com/apk/res/android" android:versionCode="1" $2>$3</manifest>
XML
  shift 3
  "$B/aapt2" link --manifest "$n.xml" -I "$JAR" -o "$n.u.apk" || return
  for abi in "$@"; do
    mkdir -p "lib/$abi"
    echo x >"lib/$abi/liba.so"
    zip -q "$n.u.apk" "lib/$abi/liba.so"
  done
  "$B/zipalign" -f 4 "$n.u.apk" "$n.z.apk"
  "$B/apksigner" sign --ks k.jks --ks-pass pass:android --out "$n.apk" "$n.z.apk"
  rm -rf lib "$n.u.apk" "$n.z.apk" "$n.xml"
}

V='android:versionName="1"'
S='<uses-sdk android:minSdkVersion="24" android:targetSdkVersion="36"/>'
A='<application android:hasCode="false"'
fazer base "package='a.dividido' $V android:isSplitRequired='true' android:requiredSplitTypes='base__abi' android:splitTypes=''" \
  "$S$A android:label='Dividido'><meta-data android:name='com.android.vending.splits.required' android:value='true'/></application>"
fazer config "package='a.dividido' split='config.arm64_v8a' configForSplit=''" "$S$A/>" arm64-v8a
fazer x86 "package='a.x86' $V" "$S$A android:label='X86'/>" x86_64
fazer v7 "package='a.v7' $V" "$S$A android:label='V7'/>" armeabi-v7a
fazer google "package='a.google' $V" "$S<uses-permission android:name='com.google.android.c2dm.permission.RECEIVE'/>$A android:label='Google'><meta-data android:name='com.google.android.gms.version' android:value='12451000'/></application>"
fazer mapas "package='a.mapas' $V" "$S$A android:label='Mapas'><uses-library android:name='com.google.android.maps' android:required='true'/></application>"
fazer biblioteca "package='a.biblioteca' $V" "$S$A android:label='Biblioteca'><uses-library android:name='org.apache.http.legacy'/></application>"
fazer futuro "package='a.futuro' $V" "<uses-sdk android:minSdkVersion='37' android:targetSdkVersion='37'/>$A android:label='Futuro'/>"
rm -f app.apks app.xapk
zip -q -j app.apks base.apk config.apk
echo '{"package_name":"a.dividido"}' >manifest.json
zip -q -j app.xapk base.apk config.apk manifest.json
printf texto >texto.apk

cp "$PACOTE/apk-runtime" ./apk-runtime
for f in base.apk config.apk app.apks app.xapk x86.apk v7.apk google.apk mapas.apk biblioteca.apk futuro.apk texto.apk; do
  rm -rf raiz
  echo "## $f"
  ./apk-runtime --raiz raiz instalar "$f" >saida.txt 2>&1
  echo "saída $?"
  head -3 saida.txt
done
