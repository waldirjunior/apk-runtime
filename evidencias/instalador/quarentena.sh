#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# O que o macOS faz com um app nosso baixado da internet, sem conta da Apple (ADR 0049). Só mexe na pasta
# dada, com um app feito aqui, e não muda nenhuma configuração do Mac.
#
#   quarentena.sh conferir PASTA   sem abrir nada: a marca em cada jeito de extrair e copiar, e a resposta
#                                  da política do sistema
#   quarentena.sh sonda PASTA      deixa PASTA/Sonda.zip, com a marca, para uma pessoa abrir pelo Finder.
#                                  ISSO MOSTRA UM AVISO NA TELA. O que a sonda viu fica em
#                                  $TMPDIR/sonda-da-quarentena.txt
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
[[ $# -eq 2 && ($1 == conferir || $1 == sonda) ]] || {
  echo "uso: quarentena.sh conferir|sonda PASTA" >&2
  exit 2
}
modo=$1
mkdir -p "$2"
cd "$2"
rm -rf Sonda.app Sonda.zip ditto unzip tar copia-cp copia-clone
marca="0083;$(printf %x "$(date +%s)");Safari;$(uuidgen)"
ler() { xattr -p com.apple.quarantine "$1" 2>/dev/null | cut -d';' -f1 || true; }

mkdir -p Sonda.app/Contents/MacOS Sonda.app/Contents/Resources
cat >sonda.c <<'C'
#include <dlfcn.h>
#include <libgen.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

// Carrega a biblioteca de dentro do pacote e, depois, uma cópia dela em outra pasta, como o Runtime faz.
int main(void) {
  char aqui[PATH_MAX], biblioteca[PATH_MAX + 64], copia[PATH_MAX], resultado[PATH_MAX], comando[3 * PATH_MAX];
  uint32_t tamanho = sizeof(aqui);
  const char* temporaria = getenv("TMPDIR");
  if (temporaria == NULL || _NSGetExecutablePath(aqui, &tamanho) != 0) return 1;
  snprintf(resultado, sizeof(resultado), "%s/sonda-da-quarentena.txt", temporaria);
  snprintf(copia, sizeof(copia), "%s/sonda-da-quarentena.dylib", temporaria);
  snprintf(biblioteca, sizeof(biblioteca), "%s/../Resources/libsonda.dylib", dirname(aqui));
  FILE* saida = fopen(resultado, "w");
  if (saida == NULL) return 1;
  fprintf(saida, "aberta de: %s\n", biblioteca);
  fprintf(saida, "biblioteca do pacote: %s\n", dlopen(biblioteca, RTLD_NOW) != NULL ? "carregou" : dlerror());
  fflush(saida);
  snprintf(comando, sizeof(comando), "/bin/cp -c '%s' '%s'", biblioteca, copia);
  if (system(comando) != 0) return 1;
  fprintf(saida, "cópia em outra pasta: %s\n", dlopen(copia, RTLD_NOW) != NULL ? "carregou" : dlerror());
  unlink(copia);
  fclose(saida);
  return 0;
}
C
echo 'int sonda(void) { return 1; }' >biblioteca.c
leve clang -o Sonda.app/Contents/MacOS/sonda sonda.c
leve clang -dynamiclib -o Sonda.app/Contents/Resources/libsonda.dylib biblioteca.c
rm sonda.c biblioteca.c
cat >Sonda.app/Contents/Info.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>apkruntime.sonda.quarentena</string>
<key>CFBundleExecutable</key><string>sonda</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
cat >direitos.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.security.cs.disable-library-validation</key><true/></dict></plist>
P
codesign --force --sign - Sonda.app/Contents/Resources/libsonda.dylib 2>/dev/null
codesign --force --sign - --options runtime --entitlements direitos.plist Sonda.app 2>/dev/null
rm direitos.plist
ditto -c -k --keepParent Sonda.app Sonda.zip
xattr -w com.apple.quarantine "$marca" Sonda.zip

if [[ $modo == sonda ]]; then
  rm -rf Sonda.app
  echo "pronto: Sonda.zip, com a marca de quarentena. Abra-o pelo Finder, e depois a Sonda."
  exit
fi
echo "macOS $(sw_vers -productVersion), $(spctl --status)"
echo "sem a marca, o app roda: $(Sonda.app/Contents/MacOS/sonda && echo sim)"
sed 's/^aberta de:.*/aberta da pasta do teste/' "$TMPDIR/sonda-da-quarentena.txt"
rm "$TMPDIR/sonda-da-quarentena.txt"
echo "a política do sistema, sem a marca: $(spctl -a -t execute Sonda.app 2>&1 | sed 's/.*: //')"
mkdir ditto unzip tar
ditto -x -k Sonda.zip ditto
unzip -q Sonda.zip -d unzip
tar -xf Sonda.zip -C tar
dentro=Sonda.app/Contents/Resources/libsonda.dylib
for jeito in ditto unzip tar; do echo "marca no que sai do zip por $jeito: $(ler "$jeito/$dentro")"; done
cp "ditto/$dentro" copia-cp
cp -c "ditto/$dentro" copia-clone
echo "marca na cópia por cp: $(ler copia-cp); por clone do APFS: $(ler copia-clone)"
echo "a política do sistema, com a marca: $(spctl -a -t execute ditto/Sonda.app 2>&1 | sed 's/.*: //')"
syspolicy_check distribution ditto/Sonda.app 2>&1 | grep -B1 -A1 Severity || true
