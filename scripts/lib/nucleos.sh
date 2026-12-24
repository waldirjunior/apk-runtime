# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# Medição de uso de núcleos de uma carga (guardrails G3), como em P.7: a cada segundo soma o %CPU
# da árvore de processos da carga, conta os compiladores (processos clang -cc1) rodando e lê o
# nice; no fim calcula a média de núcleos pelo tempo de CPU consumido (rusage) sobre o tempo de
# parede. Requer scripts/lib/ambiente.sh carregado antes.
#
#   medir_nucleos NOME TRABALHO COMANDO...   roda o comando (saída em TRABALHO/NOME.log), imprime
#                                             uma linha de resumo e falha se a média ou o número de
#                                             compiladores passar de NUCLEOS_MAX ou se algum
#                                             processo rodar com nice menor que o de limitado

amostrar() {
  local raiz="$1" destino="$2"
  while kill -0 "$raiz" 2>/dev/null; do
    ps -A -ww -o pid=,ppid=,pcpu=,nice=,args= | awk -v raiz="$raiz" -v nice_min="$PRIORIDADE_NICE" '
      { pai[$1] = $2; cpu[$1] = $3; nv[$1] = $4; nome[$1] = $5; cc1[$1] = ($0 ~ / -cc1 /) }
      END {
        for (p in pai) {
          q = p; dentro = 0
          while (q in pai && q > 1) { if (q == raiz) { dentro = 1; break }; q = pai[q] }
          if (!dentro) continue
          total += cpu[p]
          if (cc1[p]) comp++
          if (nome[p] !~ /^\(|(bash|sh|nice|taskpolicy|lockf)$/ && nv[p] < nice_min) baixos = baixos " " nome[p] "(" nv[p] ")"
        }
        printf "%.0f %d %s\n", total, comp, (baixos == "" ? "-" : baixos)
      }' >>"$destino"
    sleep 1
  done
}

segundos() {
  printf '%s\n' "$1" | awk -F'[ms]' '{print $1 * 60 + $2}'
}

medir_nucleos() {
  local nome="$1" trabalho="$2" amostras="$2/$1.amostras" tempos="$2/$1.tempo"
  shift 2
  : >"$amostras"
  local inicio fim
  inicio="$(date +%s)"
  set -m
  (
    "$@"
    times >"$tempos"
  ) >"$trabalho/$nome.log" 2>&1 &
  local grupo=$!
  set +m
  amostrar "$grupo" "$amostras" &
  local amostrador=$!
  local status=0
  wait "$grupo" || status=$?
  wait "$amostrador" || true
  ((status == 0)) || falha "carga $nome falhou; veja $trabalho/$nome.log"

  fim="$(date +%s)"
  local real usuario sistema
  real=$((fim - inicio))
  usuario="$(segundos "$(awk 'NR == 2 {print $1}' "$tempos")")"
  sistema="$(segundos "$(awk 'NR == 2 {print $2}' "$tempos")")"
  awk -v nome="$nome" -v real="$real" -v u="$usuario" -v s="$sistema" -v max="$NUCLEOS_MAX" \
    -v nice_min="$PRIORIDADE_NICE" '
    { n++; cpu[n] = $1; if ($1 > pico) pico = $1; if ($2 > comp) comp = $2
      if ($3 != "-") { $1 = ""; $2 = ""; baixos[$0] = 1 } }
    END {
      media = (u + s) / real
      for (i = 1; i <= n; i++) for (j = i + 1; j <= n; j++) if (cpu[j] < cpu[i]) { t = cpu[i]; cpu[i] = cpu[j]; cpu[j] = t }
      p95 = n ? cpu[int(n * 0.95) > 0 ? int(n * 0.95) : 1] : 0
      printf "%s: %.1f s de parede, %.1f s de CPU, média %.2f núcleos; amostras de %%CPU: p95 %.0f%%, pico %.0f%%; compiladores simultâneos no máximo: %d\n", nome, real, u + s, media, p95, pico, comp
      for (b in baixos) lista = lista b
      falhou = 0
      if (media > max) { printf "FALHA %s: média de %.2f núcleos acima de %d\n", nome, media, max; falhou = 1 }
      if (comp > max) { printf "FALHA %s: %d compiladores ao mesmo tempo\n", nome, comp; falhou = 1 }
      if (lista != "") { printf "FALHA %s: processos com nice abaixo de %d:%s\n", nome, nice_min, lista; falhou = 1 }
      exit falhou
    }' "$amostras"
}
