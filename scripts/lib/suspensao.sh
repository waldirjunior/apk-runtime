# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# O repouso do Mac durante uma execução longa (verificar e scripts/integrar). O repouso por inatividade
# é segurado; a tampa fechada suspende o Mac mesmo assim, e o relato diz por quanto tempo.
# Depende de scripts/lib/ambiente.sh, já carregado por quem chama.

vigiar_suspensao() {
  /usr/bin/caffeinate -i -w $$ </dev/null >/dev/null 2>&1 9>&- &
  disown
  SUSPENSO_NO_INICIO="$(/usr/bin/python3 "$RAIZ/scripts/suspensao.py" agora)"
}

# relatar_suspensao [ARQUIVO]: ARQUIVO tem os testes que atravessaram a suspensão.
relatar_suspensao() {
  /usr/bin/python3 "$RAIZ/scripts/suspensao.py" relato "$SUSPENSO_NO_INICIO" "$@"
}
