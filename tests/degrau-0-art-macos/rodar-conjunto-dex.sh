#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Roda cada programa do conjunto DEX de D0.1 (apps/dex-testes/) no ART compilado para macOS, por
# scripts/executar-art, com prazo, e compara a saída com a esperada. Não falha quando um programa
# diverge: registra o resultado de cada um, com as primeiras linhas de erro, em
# evidencias/degrau-0/<arquivo> (padrão conjunto-dex.txt). Requer scripts/compilar-dex-testes,
# scripts/compilar-art e scripts/compilar-boot-classpath.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

EVIDENCIA="$RAIZ/evidencias/degrau-0/${1:-conjunto-dex.txt}"
PROGRAMAS="$RAIZ/apps/dex-testes/programas.json"
ESPERADO="$RAIZ/apps/dex-testes/esperado"
DEX="$SAIDA/dex-testes/dex-testes.jar"
JNI="$SAIDA/dex-testes/libdextestes_jni.dylib"
PRAZO_S=120

[[ -f $DEX ]] || falha "conjunto DEX ausente: rode scripts/compilar-dex-testes"

# Roda o comando num grupo de processos próprio e, vencido o prazo, mata o grupo inteiro:
# executar-art roda o dalvikvm como processo filho, que sobreviveria a um sinal só no pai.
com_prazo() {
  /usr/bin/perl -e '
    my $prazo = shift;
    my $filho = fork() // die "fork: $!";
    if ($filho == 0) { setpgrp(0, 0); exec(@ARGV) or die "exec: $!"; }
    setpgrp($filho, $filho);
    $SIG{ALRM} = sub { kill("KILL", -$filho); waitpid($filho, 0); exit(142); };
    alarm($prazo);
    waitpid($filho, 0);
    exit($? & 127 ? 128 + ($? & 127) : $? >> 8);
  ' "$@"
}
TRABALHO="$(mktemp -d "$SAIDA/conjunto-dex.XXXXXX")"
trap 'rm -rf "$TRABALHO"' EXIT

# Uma linha por programa: classe, opções da VM e argumentos, separados por "|" (campo vazio não
# some, como some entre tabulações no read).
/usr/bin/python3 -I -c '
import json, sys
for p in json.load(open(sys.argv[1]))["programas"]:
    print("|".join([p["classe"], " ".join(p.get("opcoes_da_vm", [])),
                     " ".join(p.get("argumentos", []))]))
' "$PROGRAMAS" >"$TRABALHO/programas.txt"

{
  printf 'Conjunto DEX de D0.1 no ART para macOS, %s\n' "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Commit %s; prazo de %s s por programa; -Xmx64m, salvo opção do programa\n' \
    "$(git -C "$RAIZ" rev-parse --short HEAD)" "$PRAZO_S"
  passaram=0
  total=0
  while IFS='|' read -r classe opcoes argumentos; do
    nome="${classe##*.}"
    pasta_vazia="$TRABALHO/vazia-$nome"
    mkdir -p "$pasta_vazia"
    argumentos="${argumentos//\{pasta_vazia\}//data/local/tmp/vazia}"
    argumentos="${argumentos//\{biblioteca_jni\}//data/local/tmp/teste/${JNI##*/}}"
    read -r -a lista_de_opcoes <<<"-Xmx64m $opcoes"
    read -r -a lista_de_argumentos <<<"$argumentos"
    status=0
    com_prazo "$PRAZO_S" "$RAIZ/scripts/executar-art" \
      --raiz-leitura "/data/local/tmp/teste=${DEX%/*}" --raiz "/data/local/tmp/vazia=$pasta_vazia" \
      "${lista_de_opcoes[@]}" -cp "/data/local/tmp/teste/${DEX##*/}" "$classe" \
      ${lista_de_argumentos[@]+"${lista_de_argumentos[@]}"} \
      >"$TRABALHO/$nome.saida" 2>"$TRABALHO/$nome.erro" || status=$?
    total=$((total + 1))
    if ((status == 0)) && cmp -s "$TRABALHO/$nome.saida" "$ESPERADO/$nome.txt"; then
      passaram=$((passaram + 1))
      printf 'passa     %s\n' "$nome"
    else
      printf 'não passa %s (código de saída %s)\n' "$nome" "$status"
      grep -E ' [EF] |Exception|Error' "$TRABALHO/$nome.erro" | head -3 |
        LC_ALL=C sed -e "s|$TRABALHO|<temporário>|g" -e "s|$RAIZ|<raiz>|g" -e 's/^/          /'
    fi
  done <"$TRABALHO/programas.txt"
  printf '%s de %s programas com a saída esperada\n' "$passaram" "$total"
} | tee "$EVIDENCIA"
