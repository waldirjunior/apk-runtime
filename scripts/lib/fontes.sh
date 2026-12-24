# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# Leitura do registro de fontes (fontes.json) e conferência do que já está em fontes/, comuns a
# scripts/baixar-aosp, scripts/baixar-repositorios, scripts/baixar-binarios e scripts/preparar-arvore.
# Requer scripts/lib/ambiente.sh carregado antes.

REGISTRO="$RAIZ/fontes.json"

# Primeira linha: a pasta do AOSP em fontes/ e o ramo. Depois, uma por projeto: caminho, endereço,
# commit registrado (ou "-") e o checkout esparso ("cone PASTAS", "padroes PADRÕES" ou "-").
ler_projetos_do_aosp() {
  /usr/bin/python3 -I -c '
import json, sys
aosp = json.load(open(sys.argv[1]))["aosp"]
print(aosp["pasta"], aosp["ramo"], sep="\t")
for projeto in aosp["projetos"]:
    url = projeto.get("url", aosp["remoto"] + projeto["caminho"])
    pastas = projeto.get("esparso", [])
    arquivos = projeto.get("arquivos", [])
    raiz = projeto.get("raiz")
    if arquivos or raiz:
        da_raiz = [f"/{r}" for r in raiz] if raiz else ["/*", "!/*/"]
        padroes = da_raiz + [f"/{p}/" for p in pastas] + [f"/{a}" for a in arquivos]
        esparso = "padroes " + " ".join(padroes)
    elif pastas:
        esparso = "cone " + " ".join(pastas)
    else:
        esparso = "-"
    print(projeto["caminho"], url, projeto.get("commit") or "-", esparso, sep="\t")
' "$REGISTRO"
}

# Uma linha por repositório: caminho, endereço e commit registrado.
ler_repositorios() {
  /usr/bin/python3 -I -c '
import json, sys
for repositorio in json.load(open(sys.argv[1])).get("repositorios", []):
    print(repositorio["caminho"], repositorio["origem"], repositorio["commit"], sep="\t")
' "$REGISTRO"
}

# Uma linha por binário: caminho, endereço, SHA-256 registrado e "opcional" ou "-".
ler_binarios() {
  /usr/bin/python3 -I -c '
import json, sys
for binario in json.load(open(sys.argv[1])).get("binarios", []):
    opcional = "opcional" if binario.get("opcional") else "-"
    print(binario["caminho"], binario["origem"], binario["sha256"], opcional, sep="\t")
' "$REGISTRO"
}

# ter_opcionais PASTA: os binários opcionais dessa pasta de fontes/ (o APK do Orca Mobile, a biblioteca
# padrão do Rust dos outros sistemas) estão lá. No clone de quem mantém o projeto eles são baixados, e o
# teste que os usa sempre roda; noutro clone, sem eles, o teste é pulado com aviso.
ter_opcionais() {
  local pasta="$1" caminho opcional
  if clone_de_quem_mantem; then
    # Quem chama pula o teste se esta função falha: aqui, a falha do download encerra o script.
    "$RAIZ/scripts/baixar-binarios" --com-opcionais ||
      falha "um binário opcional não foi baixado, e no clone de quem mantém o projeto ele é exigido"
    return
  fi
  while IFS=$'\t' read -r caminho _ _ opcional; do
    if [[ $opcional == opcional && $caminho == "$pasta"* && ! -f $FONTES/$caminho ]]; then
      printf 'pulado: falta %s, que é opcional. Para rodar este teste: scripts/baixar-binarios --com-opcionais\n' "$caminho"
      return 1
    fi
  done < <(ler_binarios)
}

_itens_em_ordem() {
  tr ' ' '\n' | sort | tr '\n' ' ' | sed 's/ $//'
}

repositorio_confere() {
  local pasta="$1" commit="$2"
  [[ -d $pasta/.git && $(git -C "$pasta" rev-parse HEAD 2>/dev/null) == "$commit" ]]
}

projeto_do_aosp_confere() {
  local pasta="$1" commit="$2" esparso="$3"
  [[ $esparso == - ]] && esparso=""
  repositorio_confere "$pasta" "$commit" &&
    [[ "$(git -C "$pasta" sparse-checkout list 2>/dev/null | _itens_em_ordem)" == "$(printf '%s\n' "${esparso#* }" | _itens_em_ordem)" ]]
}
