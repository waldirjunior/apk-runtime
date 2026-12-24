# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# Travas comuns a todas as árvores do projeto (guardrails G3), com o lockf do macOS, em arquivos no
# diretório comum do git:
#
#   trabalho-pesado.trava   um trabalho pesado por vez na máquina. Quem já a tem exporta
#                           APK_RUNTIME_TRAVA_PESADA=1, e as chamadas de dentro não a pedem de novo.
#   integracao.trava        uma integração em main por vez (scripts/integrar).
#
# Quem espera mostra, a cada troca, a árvore e o comando que estão com a trava. A espera sai na
# saída de erro com que o script começou (descritor 9), mesmo que a do comando vá para um arquivo.
# Carregado por scripts/lib/ambiente.sh.

{ true >&9; } 2>/dev/null || exec 9>&2

pasta_comum_do_git() {
  git -C "$RAIZ" rev-parse --path-format=absolute --git-common-dir
}

# Processo que roda sob a trava ARQUIVO: PID, tempo decorrido e comando. O lockf que espera ainda
# não tem filho; o que tem a trava tem.
_quem_tem_a_trava() {
  ps -A -ww -o pid=,ppid=,etime=,args= | LC_ALL=C awk -v trava="$1" '
    { pid = $1; pai[pid] = $2; tempo[pid] = $3
      if ($4 ~ /(^|\/)lockf$/ && index($0, trava)) lockf[pid] = 1
      sub(/^ *[0-9]+ +[0-9]+ +[^ ]+ +/, ""); comando[pid] = $0 }
    END { for (pid in pai) if (pai[pid] in lockf) { print pid "\t" tempo[pid] "\t" comando[pid]; exit } }'
}

_arvore_do_processo() {
  local pasta
  pasta="$(lsof -a -p "$1" -d cwd -Fn 2>/dev/null | sed -n 's/^n//p')"
  git -C "${pasta:-/}" rev-parse --show-toplevel 2>/dev/null || printf '%s\n' "${pasta:-pasta desconhecida}"
}

_eh_ancestral() {
  local pid=$$
  while ((pid > 1)); do
    [[ $pid != "$1" ]] || return 0
    pid="$(ps -o ppid= -p "$pid" | tr -d ' ')"
    [[ -n $pid ]] || return 1
  done
  return 1
}

# Roda em segundo plano enquanto o lockf espera, até ser encerrado por quem obtém a trava.
_mostrar_espera() {
  local trava="$1" nome anterior="" pid tempo comando
  nome="$(basename "$trava" .trava)"
  while kill -0 $$ 2>/dev/null; do
    IFS=$'\t' read -r pid tempo comando < <(_quem_tem_a_trava "$trava") || pid=""
    if [[ -n $pid && $pid != "$anterior" ]]; then
      printf 'esperando a trava %s: está com %s há %s, em: %.160s\n' "$nome" \
        "$(_arvore_do_processo "$pid" | sed "s|^$HOME|~|")" "$tempo" "$comando"
      anterior="$pid"
    fi
    sleep 2 >/dev/null 2>&1 9>&-
  done
}

# com_trava ARQUIVO VARIAVEL COMANDO...: roda COMANDO com a trava e com VARIAVEL=1 no ambiente.
com_trava() {
  local trava="$1" variavel="$2" pid
  shift 2
  if /usr/bin/lockf -s -t 0 -k "$trava" /usr/bin/true; then
    env "$variavel=1" /usr/bin/lockf -k "$trava" "$@" 9>&-
    return
  fi
  # A trava tomada à mão por quem chamou este script, sem a variável, já é desta execução.
  IFS=$'\t' read -r pid _ < <(_quem_tem_a_trava "$trava") || pid=""
  if [[ -n $pid ]] && _eh_ancestral "$pid"; then
    env "$variavel=1" "$@" 9>&-
    return
  fi
  _mostrar_espera "$trava" </dev/null >&9 2>&9 &
  local vigia=$!
  disown "$vigia"
  # shellcheck disable=SC2016
  env "$variavel=1" /usr/bin/lockf -k "$trava" /bin/bash -c \
    'kill "$0" 2>/dev/null; printf "trava %s obtida\n" "$1" >&9; shift; exec "$@" 9>&-' \
    "$vigia" "$(basename "$trava" .trava)" "$@"
}

# pesado COMANDO...: roda COMANDO, externo, com a trava de trabalho pesado, se quem chama ainda não
# a tem.
pesado() {
  if [[ ${APK_RUNTIME_TRAVA_PESADA:-} == 1 ]]; then
    "$@" 9>&-
    return
  fi
  com_trava "$(pasta_comum_do_git)/trabalho-pesado.trava" APK_RUNTIME_TRAVA_PESADA "$@"
}

# segurar_trava_pesada "$0" "$@": no começo de um script que mede ou que não pode ser intercalado,
# recomeça o script inteiro sob a trava.
segurar_trava_pesada() {
  [[ ${APK_RUNTIME_TRAVA_PESADA:-} != 1 ]] || return 0
  pesado "$@"
  exit
}
