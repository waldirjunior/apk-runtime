# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# Chamada única do Gradle do projeto services/, sem daemon e com a saída em saida/.

gradle_services() {
  limitado "${REPETIVEL[@]}" gradle --project-dir "$RAIZ/services" \
    --project-cache-dir "$SAIDA/services/gradle" --no-daemon --max-workers="$THREADS_JVM" \
    --console=plain --warning-mode="$AVISOS_DO_GRADLE" "$@"
}
