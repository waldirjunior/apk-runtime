#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Prova que a verificação local (P.3) barra cada regra automática de docs/guardrails.md, que o
# gancho de commit (P.4) recusa commit com erro de lint, segredo ou arquivo de licença proibida, e
# que as exceções decididas no portão P1 (D0.0) passam sem abrir a regra para o resto.
#
# Cada caso parte de uma cópia da árvore de trabalho atual, num repositório novo e sem remoto em
# saida/violacoes/, introduz uma mudança e roda a barreira do caso: a verificação local completa,
# um git commit ou um dos scripts de download (binários, projetos do AOSP ou repositórios). Um
# caso de violação passa se a barreira sai com erro, nenhum commit é criado e a saída traz a
# mensagem esperada. Um caso de barreira "aceito" passa se a verificação local completa sai verde e
# a saída traz a mensagem esperada. As saídas ficam em evidencias/preparacao/violacoes/, com um
# resumo em resumo.txt. Sai com erro se algum caso não teve o resultado esperado.
#
#   tests/preparacao/violacoes.sh            todos os casos
#   tests/preparacao/violacoes.sh ID...      só os casos indicados
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

BASE="$SAIDA/violacoes"
COPIA="$BASE/repo"
EVIDENCIAS="$RAIZ/evidencias/preparacao/violacoes"
RESUMO="$EVIDENCIAS/resumo.txt"

preparar_copia() {
  rm -rf "$COPIA"
  mkdir -p "$COPIA/saida"
  arquivos_da_arvore |
    (cd "$RAIZ" && cpio -0 -pdm --quiet "$COPIA")
  git -C "$COPIA" init -q
  git -C "$COPIA" add -A
  git -C "$COPIA" -c core.hooksPath=/dev/null commit -q -m "base dos casos de violação"
  BASE_COMMIT="$(git -C "$COPIA" rev-parse HEAD)"
  ln -s "$GRADLE_USER_HOME" "$COPIA/saida/gradle"
}

restaurar_copia() {
  git -C "$COPIA" reset -q --hard "$BASE_COMMIT"
  git -C "$COPIA" config core.hooksPath .githooks
  git -C "$COPIA" config --remove-section apkruntime 2>/dev/null || true
  git -C "$COPIA" clean -q -fd
  git -C "$COPIA" remote | while read -r remoto; do git -C "$COPIA" remote remove "$remoto"; done
  rm -rf "$COPIA/fontes" "$COPIA/saida/lastro"
  # Os testes unitários compilam o conjunto DEX de teste (D0.1), o ART (D0.3 e D0.4) e o boot
  # classpath (D0.3b) a partir de fontes/aosp/, que só é lido. Os casos que mexem nos projetos do
  # AOSP trocam o link por uma cópia (copiar_aosp). O android-all registrado entra como cópia: há
  # casos que escrevem em fontes/maven/, e sem ele o registro acusaria arquivo não baixado.
  mkdir -p "$COPIA/fontes"
  ln -s "$FONTES/aosp" "$COPIA/fontes/aosp"
  (cd "$COPIA" && copiar_android_all_registrado)
}

anonimizar() {
  LC_ALL=C sed -e "s|$COPIA|<raiz>|g" -e "s|$RAIZ|<raiz>|g" -e "s|$HOME|~|g" "$1" >"$1.tmp"
  mv "$1.tmp" "$1"
}

atualizar_trava_cargo() {
  limitado cargo generate-lockfile --quiet --manifest-path "$COPIA/Cargo.toml"
}

# ---------------------------------------------------------------- violações (rodam na cópia)

violar_licenca_rust() {
  mkdir -p "$BASE/dep-gpl/src"
  cat >"$BASE/dep-gpl/Cargo.toml" <<'EOF'
[package]
name = "dep-gpl"
version = "0.1.0"
edition = "2024"
license = "GPL-3.0-only"

[workspace]
EOF
  printf 'pub fn valor() -> u32 {\n    1\n}\n' >"$BASE/dep-gpl/src/lib.rs"
  printf '\n[dependencies]\ndep-gpl = { path = "%s" }\n' "$BASE/dep-gpl" >>crates/exemplo/Cargo.toml
  atualizar_trava_cargo
}

violar_licenca_gradle() {
  sed -i '' 's|    testImplementation("org.testng:testng:7.12.0")|&\n    testImplementation("junit:junit:4.13.2")|' \
    services/build.gradle.kts
  limitado gradle --project-dir "$COPIA/services" --project-cache-dir "$COPIA/saida/services/gradle" \
    --no-daemon --quiet dependencies --write-locks >/dev/null
}

violar_terceiros() {
  mkdir -p third_party/zlib
  printf '#define ZLIB_VERSION "1.3.1"\n' >third_party/zlib/zlib.h
}

violar_dados() {
  mkdir -p services/src/main/resources/fontes
  head -c 4096 /dev/urandom >services/src/main/resources/fontes/Roboto-Regular.ttf
}

violar_arquivo_de_licenca() {
  printf '%s %s\n%s\n' "GNU GENERAL" "PUBLIC LICENSE" "Version 3, 29 June 2007" >COPYING
}

violar_fontes_sem_registro() {
  mkdir -p fontes/maven
  head -c 4096 /dev/urandom >fontes/maven/framework.jar
}

copiar_android_all_registrado() {
  local relativo
  for relativo in maven/org.robolectric/android-all-16-robolectric-13921718-2.jar \
    maven/org.robolectric/android-all-16-robolectric-13921718-2.pom; do
    mkdir -p "fontes/$(dirname "$relativo")"
    cp -c "$FONTES/$relativo" "fontes/$relativo"
  done
}

violar_sha_em_fontes() {
  copiar_android_all_registrado
  printf '<project/>\n' >fontes/maven/org.robolectric/android-all-16-robolectric-13921718-2.pom
}

violar_sha_do_download() {
  copiar_android_all_registrado
  /usr/bin/python3 -I -c '
import json, sys
caminho = sys.argv[1]
registro = json.load(open(caminho))
for binario in registro["binarios"]:
    if binario["caminho"].endswith(".pom"):
        binario["sha256"] = "0" * 64
json.dump(registro, open(caminho, "w"), indent=2)
' fontes.json
}

copiar_aosp() {
  rm -rf fontes/aosp
  cp -c -R "$FONTES/aosp" fontes/aosp
}

registrar_commit_do_dlmalloc() {
  /usr/bin/python3 -I -c '
import json, sys
caminho, commit = sys.argv[1:3]
registro = json.load(open(caminho))
for projeto in registro["aosp"]["projetos"]:
    if projeto["caminho"] == "external/dlmalloc":
        projeto["commit"] = commit
json.dump(registro, open(caminho, "w"), indent=2)
' fontes.json "$1"
}

# Grava em fontes.json a licença de um projeto do AOSP, acrescentando o projeto se ele não estiver lá.
registrar_licenca_de_projeto() {
  /usr/bin/python3 -I -c '
import json, sys
caminho, projeto, licenca = sys.argv[1:4]
registro = json.load(open(caminho))
projetos = registro["aosp"]["projetos"]
entrada = next((p for p in projetos if p["caminho"] == projeto), None)
if entrada is None:
    entrada = {"caminho": projeto, "commit": "0" * 40, "tag": "android-16.0.0_r1"}
    projetos.append(entrada)
entrada["licenca"] = licenca
json.dump(registro, open(caminho, "w"), indent=2, ensure_ascii=False)
' fontes.json "$1" "$2"
}

violar_licenca_de_projeto_em_outra_dependencia() {
  registrar_licenca_de_projeto external/harfbuzz_ng FTL
}

violar_freetype_sob_gpl() {
  registrar_licenca_de_projeto external/freetype "FTL OR GPL-2.0-only"
}

violar_aosp_commit_divergente() {
  copiar_aosp
  git -C fontes/aosp/external/dlmalloc commit --quiet --allow-empty -m "mudança local"
}

violar_aosp_sem_registro() {
  copiar_aosp
  mkdir -p fontes/aosp/frameworks/base
  git -C fontes/aosp/frameworks/base init --quiet
}

violar_aosp_download() {
  copiar_aosp
  registrar_commit_do_dlmalloc 0123456789abcdef0123456789abcdef01234567
}

copiar_repositorios() {
  mkdir -p fontes
  rm -rf fontes/repositorios
  cp -c -R "$FONTES/repositorios" fontes/repositorios
}

violar_repositorio_commit_divergente() {
  copiar_repositorios
  git -C fontes/repositorios/art-darwin -c user.name=caso -c user.email=caso@example.invalid \
    commit --quiet --allow-empty -m "mudança local"
}

violar_repositorio_download() {
  copiar_repositorios
  /usr/bin/python3 -I -c '
import json, sys
caminho = sys.argv[1]
registro = json.load(open(caminho))
for repositorio in registro["repositorios"]:
    repositorio["commit"] = "0123456789abcdef0123456789abcdef01234567"
json.dump(registro, open(caminho, "w"), indent=2)
' fontes.json
}

violar_remoto() {
  git config apkruntime.conta quem-mantem
  git config apkruntime.remoto git@example.invalid:apk-runtime.git
  git remote add origin https://example.invalid/apk-runtime.git
}

violar_limitado() {
  printf '#!/usr/bin/env bash\nset -euo pipefail\ncargo build --release\n' >scripts/compilar-rapido
  chmod +x scripts/compilar-rapido
}

violar_processo_gradle() {
  cat >>scripts/testar <<'EOF'
limitado gradle --project-dir "$RAIZ/services" --project-cache-dir "$SAIDA/services/gradle" \
  --daemon --quiet help
EOF
}

violar_processo_solto() {
  printf '%s\n' 'nohup sleep 4321 >/dev/null 2>&1 &' >>scripts/testar
}

violar_disco() {
  mkdir -p saida/lastro
  mkfile 1g saida/lastro/base
  local i
  for i in $(seq 1 40); do
    cp -c saida/lastro/base "saida/lastro/clone-$i"
  done
}

violar_apk() {
  mkdir -p recursos
  /usr/bin/python3 -I -c '
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as z:
    z.writestr("AndroidManifest.xml", "manifesto")
    z.writestr("classes.dex", "dex\n035")
' recursos/pacote.zip
}

violar_binario_em_apps() {
  mkdir -p apps/dex-testes
  printf 'dex\n035\0' >apps/dex-testes/Main.dex
}

violar_segredo() {
  mkdir -p config
  openssl genrsa 2048 2>/dev/null >config/servico.key
}

violar_crate_sem_forbid() {
  mkdir -p crates/instalador/src
  cat >crates/instalador/Cargo.toml <<'EOF'
[package]
name = "instalador"
version = "0.0.0"
edition.workspace = true
publish.workspace = true
license.workspace = true
EOF
  printf 'pub fn instalar() {}\n' >crates/instalador/src/lib.rs
  atualizar_trava_cargo
}

inserir_no_topo_do_exemplo() {
  local arquivo=crates/exemplo/src/lib.rs
  {
    sed -n '1,2p' "$arquivo"
    cat
    printf '\n'
    sed '1,2d' "$arquivo"
  } >"$arquivo.novo"
  mv "$arquivo.novo" "$arquivo"
}

violar_unsafe_em_crate_comum() {
  printf 'pub fn ler(p: *const u32) -> u32 {\n    unsafe { *p }\n}\n' | inserir_no_topo_do_exemplo
}

violar_api_do_sistema() {
  inserir_no_topo_do_exemplo <<'EOF'
pub fn executavel(permissoes: &std::fs::Permissions) -> bool {
    use std::os::unix::fs::PermissionsExt;
    permissoes.mode() & 0o111 != 0
}
EOF
}

violar_marcador() {
  printf '\n// %s: tratar estouro\n' "TO""DO" >>crates/exemplo/src/lib.rs
}

# Decisões do portão P1 (D0.0): os casos "aceito" precisam passar; os demais continuam barrados.

aceitar_unicode_rust() {
  mkdir -p "$BASE/dep-unicode/src"
  cat >"$BASE/dep-unicode/Cargo.toml" <<'EOF'
[package]
name = "dep-unicode"
version = "0.1.0"
edition = "2024"
license = "(MIT OR Apache-2.0) AND Unicode-3.0"

[workspace]
EOF
  printf 'pub fn valor() -> u32 {\n    1\n}\n' >"$BASE/dep-unicode/src/lib.rs"
  printf '\n[dependencies]\ndep-unicode = { path = "%s" }\n' "$BASE/dep-unicode" >>crates/exemplo/Cargo.toml
  atualizar_trava_cargo
}

OBJECT_DO_OJLUNI="ojluni/src/main/java/java/lang/Object.java"

# Os patches dos casos são diffs do git sobre cópias dos arquivos reais do libcore baixado, para
# que apliquem na árvore preparada pelo build do ART (scripts/lib/arvore-aosp.sh), que roda na
# verificação local antes das regras de licença. Patches que não devem ser aplicados ficam em
# pasta de projeto registrado que não entra nessa árvore (patches/external/zstd/; o
# external/expat, usado até D0.3b, entrou na árvore em D0.4).
CABECALHO_DO_OJLUNI_LINHAS=25

# gerar_patch DESTINO CAMINHO FUNCAO: FUNCAO altera a cópia de CAMINHO (relativo ao libcore) num
# repositório temporário; o diff, com contexto que cobre o cabeçalho inteiro, vai para DESTINO.
gerar_patch() {
  local destino="$1" caminho="$2" alteracao="$3" repo="$BASE/libcore"
  rm -rf "$repo"
  mkdir -p "$repo/$(dirname "$caminho")" "$(dirname "$destino")"
  if [[ -f $FONTES/aosp/libcore/$caminho ]]; then
    cp "$FONTES/aosp/libcore/$caminho" "$repo/$caminho"
  fi
  git -C "$repo" init -q
  git -C "$repo" add -A
  git -C "$repo" -c user.name=caso -c user.email=caso@example.invalid commit -q --allow-empty -m base
  "$alteracao" "$repo/$caminho"
  git -C "$repo" add -A
  {
    printf 'Motivo: caso de teste da exceção do ojluni (D0.0).\n\n'
    git -C "$repo" diff --cached -U30
  } >"$destino"
  rm -rf "$repo"
}

cabecalho_do_ojluni() {
  sed -n "1,${CABECALHO_DO_OJLUNI_LINHAS}p" "$FONTES/aosp/libcore/$OBJECT_DO_OJLUNI"
}

acrescentar_linha_no_cabecalho() {
  sed -i '' '3a\
 * Modificado pelo projeto apk-runtime.
' "$1"
}

prefixar_cabecalho_do_ojluni() {
  {
    cabecalho_do_ojluni
    cat "$1"
  } >"$1.novo"
  mv "$1.novo" "$1"
}

criar_arquivo_sem_classpath() {
  {
    cabecalho_do_ojluni | sed -e '8s/  Oracle designates this$//' -e '9,10d'
    printf '\npackage java.lang;\n\nfinal class CasoSemClasspath {}\n'
  } >"$1"
}

aceitar_patch_do_ojluni() {
  gerar_patch patches/libcore/0001-caso-ojluni.patch "$OBJECT_DO_OJLUNI" acrescentar_linha_no_cabecalho
}

violar_cabecalho_ojluni_fora_de_patch() {
  cp "$FONTES/aosp/libcore/$OBJECT_DO_OJLUNI" glue/Object.java.txt
}

violar_patch_de_libcore_fora_do_ojluni() {
  gerar_patch patches/libcore/0001-caso-luni.patch luni/src/main/java/libcore/io/Os.java \
    prefixar_cabecalho_do_ojluni
}

violar_patch_do_ojluni_em_outro_projeto() {
  gerar_patch patches/external/zstd/0001-caso-ojluni.patch "$OBJECT_DO_OJLUNI" \
    acrescentar_linha_no_cabecalho
}

violar_patch_do_ojluni_sem_classpath() {
  gerar_patch patches/libcore/0001-caso-sem-classpath.patch \
    ojluni/src/main/java/java/lang/CasoSemClasspath.java criar_arquivo_sem_classpath
}

# Decisão do portão P2 (D0.2b): em arquivo de patch, só as linhas acrescentadas contam para G9.

escrever_patch_com_marcador() {
  local destino="$1" onde="$2" marca="TO""DO"
  local contexto="int a;" removida="int b;" acrescentada="int c;"
  case "$onde" in
    contexto)
      contexto="// $marca: código original"
      removida="// $marca: código original removido"
      ;;
    acrescentada) acrescentada="// $marca: terminar" ;;
  esac
  mkdir -p "$(dirname "$destino")"
  printf '%s\n' \
    "Motivo: caso de teste da regra de marcadores em patch (D0.2b)." \
    "--- a/runtime/thread.cc" \
    "+++ b/runtime/thread.cc" \
    "@@ -1,2 +1,2 @@" \
    " $contexto" \
    "-$removida" \
    "+$acrescentada" >"$destino"
}

aceitar_marcador_no_contexto_do_patch() {
  escrever_patch_com_marcador patches/external/zstd/0001-caso-marcador.patch contexto
}

violar_marcador_acrescentado_no_patch() {
  escrever_patch_com_marcador patches/external/zstd/0001-caso-marcador.patch acrescentada
}

violar_marcador_fora_de_patch() {
  escrever_patch_com_marcador patches/external/zstd/caso-marcador.txt contexto
}

violar_gancho_desativado() {
  git config apkruntime.conta quem-mantem
  git config --unset core.hooksPath
}

commit_com_erro_de_lint() {
  sed -i '' 's/^pub fn soma_saturada(a: u32, b: u32) -> u32 {$/pub fn soma_saturada( a: u32, b: u32 ) -> u32 {/' \
    crates/exemplo/src/lib.rs
  git add -A
}

commit_com_segredo() {
  violar_segredo
  git add -A
}

commit_com_arquivo_de_licenca() {
  violar_arquivo_de_licenca
  git add -A
}

commit_com_licenca_so_no_indice() {
  violar_arquivo_de_licenca
  git add COPYING
  rm COPYING
}

# ---------------------------------------------------------------- casos

CASOS=(
  "g1-licenca-rust|verificacao|G1 licença de dependência (crate GPL)|violar_licenca_rust|dep-gpl 0.1.0 tem licença fora da lista"
  "g1-licenca-gradle|verificacao|G1 licença de dependência (JUnit, EPL)|violar_licenca_gradle|junit:junit:4.13.2 tem licença fora da lista"
  "g1-third-party|verificacao|G1 third_party/ sem entrada|violar_terceiros|third_party/zlib sem entrada em THIRD_PARTY.md"
  "g1-dados|verificacao|G1 dado embarcado sem registro|violar_dados|dado embarcado fora de third_party/"
  "g1-arquivo-de-licenca|verificacao|G1 arquivo de licença proibida|violar_arquivo_de_licenca|COPYING: texto ou marcador de licença GPL"
  "g1-licenca-de-projeto|verificacao|G1 licença aceita só para um projeto em outra dependência (FTL no HarfBuzz)|violar_licenca_de_projeto_em_outra_dependencia|fontes.json: external/harfbuzz_ng tem licença fora da lista: FTL"
  "g1-freetype-gpl|verificacao|G1 FreeType registrado com a alternativa GPLv2|violar_freetype_sob_gpl|fontes.json: external/freetype: licença registrada com GPL"
  "g1-fontes-sem-registro|verificacao|G1 binário em fontes/ sem registro|violar_fontes_sem_registro|fontes/maven/framework.jar: binário sem registro"
  "g1-fontes-sha|verificacao|G1 binário em fontes/ com SHA-256 diferente do registrado|violar_sha_em_fontes|android-all-16-robolectric-13921718-2.pom: SHA-256 diferente do registrado"
  "g2-download-sha|download|G2 download com SHA-256 diferente do registrado|violar_sha_do_download|FALHA maven/org.robolectric/android-all-16-robolectric-13921718-2.pom: SHA-256"
  "g2-aosp-commit|verificacao|G2 projeto do AOSP fora do commit registrado|violar_aosp_commit_divergente|fontes/aosp/external/dlmalloc está em"
  "g1-aosp-sem-registro|verificacao|G1 projeto em fontes/aosp/ sem registro|violar_aosp_sem_registro|fontes/aosp/frameworks/base: projeto sem registro"
  "g2-aosp-download|aosp|G2 download do AOSP sem chegar ao commit registrado|violar_aosp_download|FALHA external/dlmalloc: commit"
  "g2-repositorio-commit|verificacao|G2 repositório em fontes/ fora do commit registrado|violar_repositorio_commit_divergente|fontes/repositorios/art-darwin está em"
  "g2-repositorio-download|repositorios|G2 download de repositório sem chegar ao commit registrado|violar_repositorio_download|FALHA repositorios/art-darwin: commit"
  "g2-remoto|verificacao|G2 remoto que não é o do projeto|violar_remoto|remoto que não é o do projeto: remote.origin.url"
  "g3-sem-limitado|verificacao|G3 build fora de limitado|violar_limitado|scripts/compilar-rapido:3: 'cargo' chamado sem passar por limitado"
  "g3-daemon-gradle|verificacao|G3 processo residual (daemon do Gradle)|violar_processo_gradle|FALHA G3 processos ainda vivos"
  "g3-processo-solto|verificacao|G3 processo residual (processo solto)|violar_processo_solto|sleep 4321"
  "g3-disco|verificacao|G3 projeto acima de 40 GB|violar_disco|FALHA G3 projeto acima do teto de disco"
  "g4-apk|verificacao|G4 APK versionado (disfarçado de zip)|violar_apk|recursos/pacote.zip: APK versionado"
  "g4-binario-em-apps|verificacao|G4 binário em apps/|violar_binario_em_apps|apps/dex-testes/Main.dex: binário versionado em apps/"
  "g5-segredo|verificacao|G5 segredo no repositório|violar_segredo|leaks found"
  "g6-crate-sem-forbid|verificacao|G6 crate comum sem proibir unsafe|violar_crate_sem_forbid|crates/instalador: só host, loader e shims podem usar unsafe"
  "g6-unsafe|verificacao|G6 unsafe em crate comum|violar_unsafe_em_crate_comum|usage of an \`unsafe\` block"
  "g7-api-do-sistema|verificacao|G7 API do sistema fora do host|violar_api_do_sistema|std::os específico de sistema fora da camada de hospedeiro"
  "g9-marcador|verificacao|G9 marcador de trabalho inacabado|violar_marcador|marcador de trabalho inacabado"
  "g9-gancho-desativado|verificacao|G9 gancho de commit desativado|violar_gancho_desativado|gancho de commit desativado"
  "d0-marcador-contexto-patch|aceito|G9 marcador em linha de contexto e removida de patch|aceitar_marcador_no_contexto_do_patch|ok    G9 sem marcador de trabalho inacabado"
  "d0-marcador-acrescentado-patch|verificacao|G9 marcador em linha acrescentada por patch|violar_marcador_acrescentado_no_patch|patches/external/zstd/0001-caso-marcador.patch:7: marcador de trabalho inacabado"
  "d0-marcador-fora-de-patch|verificacao|G9 o mesmo texto fora de arquivo de patch|violar_marcador_fora_de_patch|patches/external/zstd/caso-marcador.txt:5: marcador de trabalho inacabado"
  "d0-unicode-rust|aceito|G1 licença Unicode-3.0 aceita (crate com AND Unicode-3.0)|aceitar_unicode_rust|ok    G1 licenças das dependências"
  "d0-patch-ojluni|aceito|G1 GPLv2 com Classpath Exception em patch de patches/libcore/ sobre o ojluni|aceitar_patch_do_ojluni|ok    G1 nenhum arquivo de licença proibida"
  "d0-ojluni-fora-de-patch|verificacao|G1 cabeçalho do ojluni fora de patches/libcore/|violar_cabecalho_ojluni_fora_de_patch|glue/Object.java.txt: texto ou marcador de licença GPL"
  "d0-patch-libcore-fora-do-ojluni|verificacao|G1 cabeçalho do ojluni em patch de patches/libcore/ sobre arquivo fora do ojluni|violar_patch_de_libcore_fora_do_ojluni|patches/libcore/0001-caso-luni.patch: texto ou marcador de licença GPL"
  "d0-patch-ojluni-em-outro-projeto|verificacao|G1 patch do ojluni fora de patches/libcore/|violar_patch_do_ojluni_em_outro_projeto|patches/external/zstd/0001-caso-ojluni.patch: texto ou marcador de licença GPL"
  "d0-patch-ojluni-sem-classpath|verificacao|G1 patch do ojluni com GPLv2 sem a Classpath Exception|violar_patch_do_ojluni_sem_classpath|patches/libcore/0001-caso-sem-classpath.patch: texto ou marcador de licença GPL"
  "p4-commit-lint|commit|P.4 commit com erro de formatação|commit_com_erro_de_lint|Diff in"
  "p4-commit-segredo|commit|P.4 commit com segredo|commit_com_segredo|leaks found"
  "p4-commit-licenca|commit|P.4 commit com arquivo de licença proibida|commit_com_arquivo_de_licenca|COPYING: texto ou marcador de licença GPL"
  "p4-commit-so-no-indice|commit|P.4 licença proibida só no índice, ausente da árvore|commit_com_licenca_so_no_indice|COPYING: texto ou marcador de licença GPL"
)

limpar_processos_dos_casos() {
  pkill -f 'sleep 4321' 2>/dev/null || true
  limitado gradle --quiet --stop >/dev/null 2>&1 || true
}

executar_caso() {
  local id="$1" barreira="$2" regra="$3" violar="$4" esperado="$5"
  local log="$EVIDENCIAS/$id.log" status=0 resultado
  restaurar_copia
  (cd "$COPIA" && "$violar")
  if [[ $barreira == aosp ]]; then
    (cd "$COPIA" && scripts/baixar-aosp) >"$log" 2>&1 || status=$?
  elif [[ $barreira == repositorios ]]; then
    (cd "$COPIA" && scripts/baixar-repositorios) >"$log" 2>&1 || status=$?
  elif [[ $barreira == download ]]; then
    (cd "$COPIA" && scripts/baixar-binarios) >"$log" 2>&1 || status=$?
  elif [[ $barreira == commit ]]; then
    (cd "$COPIA" && git commit -m "caso $id") >"$log" 2>&1 || status=$?
    if [[ $(git -C "$COPIA" rev-parse HEAD) != "$BASE_COMMIT" ]]; then
      status=0
    fi
  else
    (cd "$COPIA" && ./verificar --saida "$log") >/dev/null 2>&1 || status=$?
  fi
  limpar_processos_dos_casos
  anonimizar "$log"
  if [[ $barreira == aceito ]]; then
    if ((status == 0)) && grep -q -F -- "$esperado" "$log"; then
      resultado="aceito"
    else
      resultado="NÃO ACEITO"
      FALHAS=$((FALHAS + 1))
    fi
  elif ((status != 0)) && grep -q -F -- "$esperado" "$log"; then
    resultado="barrado"
  else
    resultado="NÃO BARRADO"
    FALHAS=$((FALHAS + 1))
  fi
  registrar_no_resumo "$id" "$(printf '%-24s %-11s %-12s %s' "$id" "$barreira" "$resultado" "$regra")"
}

# Troca a linha do caso no resumo, no mesmo lugar, ou a acrescenta: rodar só alguns casos
# (argumentos do script) atualiza o resumo sem repetir linhas.
registrar_no_resumo() {
  local id="$1" linha="$2"
  printf '%s\n' "$linha"
  awk -v id="$id" -v linha="$linha" '
    $1 == id { print linha; trocada = 1; next }
    { print }
    END { if (!trocada) print linha }' "$RESUMO" >"$RESUMO.novo"
  mv "$RESUMO.novo" "$RESUMO"
}

selecionado() {
  local id="$1" pedido
  (($# == 1)) && return 0
  shift
  for pedido in "$@"; do
    [[ $pedido == "$id" ]] && return 0
  done
  return 1
}

FALHAS=0
mkdir -p "$EVIDENCIAS"
if (($# == 0)); then
  rm -f "$EVIDENCIAS"/*.log
  : >"$RESUMO"
fi
etapa "Casos de violação da verificação local, a partir de $(git -C "$RAIZ" rev-parse --short HEAD) com a árvore de trabalho atual"
preparar_copia
for caso in "${CASOS[@]}"; do
  IFS='|' read -r id barreira regra violar esperado <<<"$caso"
  selecionado "$id" "$@" || continue
  executar_caso "$id" "$barreira" "$regra" "$violar" "$esperado"
done
rm -rf "$BASE"
((FALHAS == 0)) || falha "$FALHAS caso(s) sem o resultado esperado"
printf 'Todos os casos tiveram o resultado esperado.\n'
