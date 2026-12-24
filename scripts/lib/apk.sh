# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# O que os scripts que compilam os apps de teste têm em comum: o d8 com os avisos do Kotlin contados,
# a montagem do APK alinhado e a assinatura com a chave de depuração. Requer
# scripts/lib/ambiente.sh carregado antes.

CHAVE="$SAIDA/apps/chave-de-depuracao"

# O d8 8.10.9 lê os metadados do Kotlin até a versão 2.2, e o kotlin-stdlib 2.5 os traz na 2.5:
# para cada classe que ele reescreve (com --min-api 26 há desaçucaramento), sai um aviso com a
# pilha do d8, quase 3 mil por compilação. Os metadados só servem à redução de código, que o d8 não
# faz. Os avisos desse tipo viram uma contagem; qualquer outra saída do d8 passa inteira.
sem_avisos_de_metadados_do_kotlin() {
  awk '
    /^Info: Class .* has malformed kotlin\.Metadata: / { omitidos++; next }
    /^Warning: An error occurred when parsing kotlin metadata\./ { omitidos++; next }
    /^Warning: Unexpected error during rewriting of Kotlin metadata for class / {
      omitidos++; pilha = 1; next
    }
    pilha && (/^com\.android\.tools\.r8\./ || /^\tat / || /^$/) { next }
    { pilha = 0; print }
    END { printf "d8: %d avisos sobre os metadados do Kotlin 2.5 omitidos\n", omitidos }'
}

# para_dex PASTA API_MINIMA ANDROID_JAR JAR...: converte os jars para DEX em PASTA.
para_dex() {
  local destino="$1" minima="$2" android_jar="$3"
  shift 3
  limitado "$ANDROID_BUILD_TOOLS/d8" --release --min-api "$minima" --thread-count "$THREADS_JVM" \
    --lib "$android_jar" --output "$destino" "$@" 2>&1 | sem_avisos_de_metadados_do_kotlin
}

# montar_apk RECURSOS DESTINO PASTA...: os recursos ligados pelo aapt2 com o conteúdo das pastas,
# sem compressão e alinhado a 4 bytes, e as bibliotecas nativas à página de 16 KB.
montar_apk() {
  local recursos="$1" destino="$2" montado="$2.montado" pasta
  shift 2
  cp "$recursos" "$montado"
  for pasta in "$@"; do
    (cd "$pasta" && limitado /usr/bin/zip -q -0 -r "$montado" .)
  done
  limitado "$ANDROID_BUILD_TOOLS/zipalign" -P 16 -f 4 "$montado" "$destino"
  rm "$montado"
}

# assinar_apk ORIGEM DESTINO: com a chave de depuração, gerada com a senha dela na primeira vez neste
# MacBook.
assinar_apk() {
  if [[ ! -f $CHAVE/chave.jks ]]; then
    mkdir -p "$CHAVE"
    /usr/bin/python3 -I -c 'import secrets; print(secrets.token_urlsafe(24))' >"$CHAVE/senha"
    leve "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$CHAVE/chave.jks" -alias depuracao \
      -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=APK Runtime, O=Depuracao" \
      -storepass:file "$CHAVE/senha" -keypass:file "$CHAVE/senha" 2>/dev/null
  fi
  leve "$ANDROID_BUILD_TOOLS/apksigner" sign --ks "$CHAVE/chave.jks" \
    --ks-pass "file:$CHAVE/senha" --v4-signing-enabled false --out "$2" "$1"
}
