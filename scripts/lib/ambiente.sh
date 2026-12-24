# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# Ambiente comum dos scripts do projeto: caminhos, PATH fixo e limites de uso da máquina (guardrails G3).
# Todo comando de build ou de teste passa por `limitado`, ou por `leve` se usa até 2 núcleos; a
# verificação local confere isso.
#
# As ferramentas são procuradas nas pastas padrão. Quem as tem em outro lugar diz onde, com
# APK_RUNTIME_HOMEBREW, ANDROID_HOME, APK_RUNTIME_NDK, APK_RUNTIME_JDK17 e APK_RUNTIME_JDK21.
# scripts/conferir-ferramentas mostra o que foi achado, o que falta e como instalar.

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"
SAIDA="$RAIZ/saida"
FONTES="$RAIZ/fontes"
NUCLEOS_MAX=6
# Ferramentas JVM (Gradle, d8) usam dois núcleos a menos de trabalho: JIT e coleta de lixo rodam em
# paralelo às threads de trabalho. Medido em P.7: d8 com 6 threads ficou em 6,4 núcleos de média; com 4, em 5,8.
THREADS_JVM=$((NUCLEOS_MAX - 2))
PRIORIDADE_NICE=10
TETO_DISCO_GB=40
export RAIZ SAIDA FONTES NUCLEOS_MAX THREADS_JVM TETO_DISCO_GB

# jdk VERSÃO PASTA: a pasta dada; sem ela, o JDK do Homebrew ou o que o macOS conhece dessa versão. Sem
# nenhum, o caminho do Homebrew, que aparece na mensagem de quem não o achou.
jdk() {
  local do_homebrew="$HOMEBREW/opt/openjdk@$1/libexec/openjdk.jdk/Contents/Home" do_macos
  if [[ -n $2 || -x $do_homebrew/bin/javac ]]; then
    printf '%s\n' "${2:-$do_homebrew}"
  elif do_macos="$(/usr/libexec/java_home -F -v "$1" 2>/dev/null)" &&
    grep -q "^JAVA_VERSION=\"$1[.\"]" "$do_macos/release" 2>/dev/null; then
    printf '%s\n' "$do_macos"
  else
    printf '%s\n' "$do_homebrew"
  fi
}

HOMEBREW="${APK_RUNTIME_HOMEBREW:-/opt/homebrew}"
# As pastas fixas vêm antes, para não pegar outra cópia de uma ferramenta; as de quem chama servem só
# para o que falta nelas.
export APK_RUNTIME_PATH="${APK_RUNTIME_PATH:-$PATH}"
export PATH="$HOMEBREW/bin:$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin:$APK_RUNTIME_PATH"
export LC_ALL=en_US.UTF-8
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_BUILD_TOOLS="$ANDROID_HOME/build-tools/36.0.0"
export ANDROID_NDK="${APK_RUNTIME_NDK:-$ANDROID_HOME/ndk/30.0.16248370}"
JAVA_HOME="$(jdk 17 "${APK_RUNTIME_JDK17:-}")"
# O javac 17 não lê os arquivos de classe do framework (versão 65); o Java gerado dos serviços falsos
# compila com o javac 21, para a versão 17 (services/build.gradle.kts).
JAVA21_HOME="$(jdk 21 "${APK_RUNTIME_JDK21:-}")"
export HOMEBREW JAVA_HOME JAVA21_HOME

export CARGO_HOME="$SAIDA/cargo"
export CARGO_TARGET_DIR="$SAIDA/cargo/target"
export CARGO_BUILD_JOBS="$NUCLEOS_MAX"
export RUST_TEST_THREADS="$NUCLEOS_MAX"
export CMAKE_BUILD_PARALLEL_LEVEL="$NUCLEOS_MAX"
export CTEST_PARALLEL_LEVEL="$NUCLEOS_MAX"
export MAKEFLAGS="-j$NUCLEOS_MAX"
export GRADLE_USER_HOME="$SAIDA/gradle"
export JAVA_TOOL_OPTIONS="-XX:ActiveProcessorCount=$NUCLEOS_MAX"
export PYTHONDONTWRITEBYTECODE=1
export RUFF_CACHE_DIR="$SAIDA/ruff"

# shellcheck source=scripts/lib/trava.sh
source "$RAIZ/scripts/lib/trava.sh"

# Prioridade baixa, sem a trava de trabalho pesado: só para o que usa até 2 núcleos.
leve() {
  nice -n "$PRIORIDADE_NICE" taskpolicy -c utility "$@" 9>&-
}

# Prioridade baixa e um trabalho pesado por vez entre todas as árvores do projeto.
limitado() {
  pesado nice -n "$PRIORIDADE_NICE" taskpolicy -c utility "$@"
}

# Antes de um comando que roda testes: os que falham depois de atravessar uma suspensão do Mac rodam de
# novo, uma vez.
# shellcheck disable=SC2034
REPETIVEL=(/usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" --comando)

# Se este é o clone de quem mantém o projeto, e não o de quem só compila ou colabora: o mesmo ajuste que
# liga a conferência do envio (scripts/conferir_envio.py).
clone_de_quem_mantem() {
  git -C "$RAIZ" config --local --get apkruntime.conta >/dev/null
}

# Um aviso do Gradle só é erro para quem mantém o projeto: noutro clone, a versão dele pode ser mais nova.
# shellcheck disable=SC2034
if clone_de_quem_mantem; then
  AVISOS_DO_GRADLE=fail
else
  AVISOS_DO_GRADLE=summary
fi

etapa() {
  printf '\n==> %s\n' "$*"
}

falha() {
  printf 'ERRO: %s\n' "$*" >&2
  exit 1
}

arquivos_da_arvore() {
  local nome
  git -C "$RAIZ" ls-files -z --cached --others --exclude-standard |
    while IFS= read -r -d '' nome; do
      if [[ -e $RAIZ/$nome || -L $RAIZ/$nome ]]; then
        printf '%s\0' "$nome"
      fi
    done
}
