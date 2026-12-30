#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Instala o APK Runtime @VERSAO@ neste Mac.
#
# Baixa o DMG desta versão, confere o SHA-256 dele, copia o APK Runtime.app para a pasta Aplicativos e o
# abre. Se a pessoa não pode escrever nela, usa a pasta Aplicativos da pasta pessoal. Não pede senha, não
# muda configuração do Mac e não mexe nos apps já instalados pelo APK Runtime. O que ele baixou sai do disco
# no fim, também se algo falhar.
#
#   instalar.sh [--sem-abrir]
#
# Installs APK Runtime @VERSAO@ on this Mac.
#
# It downloads this version's DMG, checks its SHA-256, copies APK Runtime.app to the Applications folder and
# opens it. If you can't write there, it uses the Applications folder inside your home folder. It asks for no
# password, changes no Mac setting and leaves the apps installed by the APK Runtime alone. What it downloaded
# is deleted at the end, also when something fails.
#
#   instalar.sh [--no-open]
#
# Tudo roda a partir da última linha: um download cortado não executa a metade que chegou.

# dizer PORTUGUÊS INGLÊS
dizer() {
  if [[ $idioma == pt ]]; then
    printf '%s\n' "$1"
  else
    printf '%s\n' "$2"
  fi
}

parar() {
  dizer "$@" >&2
  exit 1
}

idioma_do_mac() {
  local primeiro
  primeiro="$(defaults read -g AppleLanguages 2>/dev/null | sed -n 's/^ *"\{0,1\}\([A-Za-z][A-Za-z]*\).*/\1/p' |
    head -1)"
  [[ $primeiro == pt ]] && printf 'pt' || printf 'en'
}

conferir_o_mac() {
  local maior menor maior_pedida menor_pedida atual
  [[ $(uname -s) == Darwin ]] ||
    parar "O APK Runtime só funciona em Mac." "The APK Runtime only works on a Mac."
  # O uname diz x86_64 num Terminal aberto pelo Rosetta.
  [[ $(sysctl -n hw.optional.arm64 2>/dev/null) == 1 ]] ||
    parar "O APK Runtime só funciona em Mac com Apple Silicon (M1 ou mais novo)." \
      "The APK Runtime only works on Macs with Apple Silicon (M1 or later)."
  atual="$(sw_vers -productVersion)"
  IFS=. read -r maior menor _ <<<"$atual"
  IFS=. read -r maior_pedida menor_pedida _ <<<"$macos_minimo"
  ((maior > maior_pedida || (maior == maior_pedida && ${menor:-0} >= menor_pedida))) ||
    parar "O APK Runtime pede o macOS $macos_minimo ou mais novo, e este Mac tem o $atual." \
      "The APK Runtime needs macOS $macos_minimo or later, and this Mac has $atual."
  ((EUID != 0)) ||
    parar "Rode sem sudo: o APK Runtime é instalado para a sua conta." \
      "Run it without sudo: the APK Runtime is installed for your account."
}

# Onde a pessoa pode escrever. Quem já o tem só na pasta pessoal fica com ele lá, e não com dois.
escolher_a_pasta() {
  local pessoal="$HOME/Applications"
  pasta="$aplicativos"
  if [[ ! -w $pasta || (! -e $pasta/$nome && -e $pessoal/$nome) ]]; then
    pasta="$pessoal"
    if [[ ! -d $pasta ]]; then
      mkdir "$pasta" 2>/dev/null && pasta_criada=1
    fi
  fi
  [[ -d $pasta && -w $pasta ]] ||
    parar "Você não pode escrever em $aplicativos nem em $pasta." \
      "You can't write to $aplicativos or to $pasta."
  app="$pasta/$nome"
}

eh_o_nosso() {
  local achado
  achado="$(plutil -extract CFBundleIdentifier raw -o - "$1/Contents/Info.plist" 2>/dev/null)"
  [[ ! -L $1 && $achado == "$identificador" ]]
}

esta_aberto() {
  ps -axww -o command= | programa="$app/Contents/MacOS/janela" awk '
    index($0, ENVIRON["programa"]) == 1 { achou = 1 }
    END { exit !achou }'
}

conferir_o_que_ja_ha() {
  [[ -e $app || -L $app ]] || return 0
  eh_o_nosso "$app" ||
    parar "Em $pasta já há um app chamado APK Runtime que não é este. Tire-o de lá e rode de novo." \
      "There is already an app called APK Runtime in $pasta that isn't this one. Move it and run this again."
  ! esta_aberto ||
    parar "O APK Runtime está aberto. Feche a janela dele e rode de novo." \
      "The APK Runtime is open. Close its window and run this again."
}

# disco_de PASTA: o disco em que ela está e quantos KB livres ele tem.
disco_de() {
  df -Pk "$1" | awk 'NR == 2 { print $1, $4 }'
}

conferir_o_espaco() {
  local do_app="$1" onde_baixa="${TMPDIR:-/tmp}" disco livres disco_do_app livres_do_app
  local para_baixar=$((tamanho_do_dmg / 1000)) para_o_app=$((tamanho_do_app * 11 / 10000))
  read -r disco livres <<<"$(disco_de "$onde_baixa")"
  read -r disco_do_app livres_do_app <<<"$(disco_de "$do_app")"
  if [[ $disco == "$disco_do_app" ]]; then
    para_o_app=$((para_o_app + para_baixar))
  elif ((livres < para_baixar)); then
    falta_espaco "$onde_baixa" "$para_baixar" "$livres"
  fi
  ((livres_do_app >= para_o_app)) || falta_espaco "$do_app" "$para_o_app" "$livres_do_app"
}

# falta_espaco PASTA PEDIDOS LIVRES, em KB
falta_espaco() {
  parar "Falta espaço no disco de $1: são precisos $(($2 / 1000)) MB, e há $(($3 / 1000))." \
    "Not enough disk space in $1: it takes $(($2 / 1000)) MB, and there are $(($3 / 1000))."
}

baixar() {
  local andamento=--silent
  [[ ! -t 2 ]] || andamento=--progress-bar
  dizer "Baixando o APK Runtime $versao ($((tamanho_do_dmg / 1000000)) MB)…" \
    "Downloading APK Runtime $versao ($((tamanho_do_dmg / 1000000)) MB)…"
  curl --fail --location --show-error "$andamento" --proto "=$protocolo" --proto-redir "=$protocolo" \
    --connect-timeout 30 --speed-limit 1000 --speed-time 60 --max-filesize "$tamanho_do_dmg" \
    --output "$dmg" "$endereco/$arquivo" </dev/null ||
    parar "O download não terminou, e nada foi instalado. Confira a internet e rode de novo." \
      "The download didn't finish, and nothing was installed. Check your connection and run this again."
  [[ $(shasum -a 256 "$dmg" | cut -c 1-64) == "$sha256" ]] ||
    parar "O arquivo baixado não é o desta versão: o SHA-256 não confere. Nada foi instalado." \
      "The downloaded file isn't this version's: its SHA-256 doesn't match. Nothing was installed."
  sem_quarentena "$dmg"
}

# Com a marca, o macOS recusa o app, que não é notarizado. Tirá-la seria decidir pela pessoa, ou por quem
# cuida do Mac dela.
sem_quarentena() {
  ! xattr -r "$1" 2>/dev/null | grep -q 'com\.apple\.quarantine$' ||
    parar "Algo neste Mac marcou o que foi baixado como quarentena, e com ela o macOS não abre o APK Runtime. \
Nada foi instalado." \
      "Something on this Mac quarantined the download, and macOS won't open the APK Runtime that way. \
Nothing was installed."
}

montar() {
  mkdir "$volume"
  # Um Ctrl+C no meio deixaria o disco montado sem ninguém saber: ele espera a montagem acabar.
  (
    trap '' HUP INT TERM
    # O SHA-256 já conferiu a imagem inteira.
    exec hdiutil attach -quiet -readonly -noverify -nobrowse -noautoopen -mountpoint "$volume" "$dmg" </dev/null
  ) || parar "O Mac não montou o arquivo baixado, e nada foi instalado." \
    "The Mac couldn't mount the downloaded file, and nothing was installed."
}

desmontar() {
  local vez
  for vez in 1 2 3 4 5 6; do
    [[ $(mount) == *" on $volume ("* ]] || return 0
    # Um antivírus pode segurar o volume por segundos.
    ((vez == 1)) || sleep 1
    hdiutil detach -quiet "$volume" </dev/null 2>/dev/null
  done
  hdiutil detach -quiet -force "$volume" </dev/null
}

assinatura_confere() {
  codesign --verify --strict --deep "$1" 2>/dev/null ||
    parar "A assinatura do APK Runtime não confere, e nada foi instalado." \
      "The APK Runtime's signature doesn't match, and nothing was installed."
}

# O app inteiro, numa pasta escondida ao lado do lugar dele, para a troca ser só de nomes.
copiar() {
  dizer "Instalando em ${pasta}…" "Installing in ${pasta}…"
  assinatura_confere "$volume/$nome"
  if ! ao_lado="$(mktemp -d "$pasta/.apk-runtime.XXXXXX")" || ! cp -R "$volume/$nome" "$ao_lado/"; then
    parar "A cópia para $pasta falhou, e nada mudou lá." "Copying to $pasta failed, and nothing changed there."
  fi
  assinatura_confere "$ao_lado/$nome"
  sem_quarentena "$ao_lado/$nome"
}

# O comando que vai no app, sem argumentos, só mostra como se usa e sai com 2.
conferir_que_roda() {
  "$ao_lado/$nome/Contents/Resources/Runtime/apk-runtime" </dev/null >/dev/null 2>&1
  [[ $? == 2 ]] ||
    parar "Este Mac não deixou o APK Runtime rodar. Se ele é de uma empresa, a regra pode ser dela. Nada foi \
instalado." \
      "This Mac didn't let the APK Runtime run. If it belongs to a company, that may be its rule. Nothing was \
installed."
}

trocar() {
  local velho="$ao_lado/velho.app"
  conferir_o_que_ja_ha
  trap '' HUP INT TERM
  if [[ -e $app ]]; then
    mv -f "$app" "$velho" 2>/dev/null ||
      parar "O Mac não deixou trocar o app em $pasta, e ele ficou como estava." \
        "The Mac didn't let the app in $pasta be replaced, and it was left as it was."
  fi
  if ! mv -f "$ao_lado/$nome" "$app" 2>/dev/null; then
    [[ ! -e $velho ]] || mv -f "$velho" "$app"
    parar "O Mac não deixou pôr o app em $pasta, e nada mudou lá." \
      "The Mac didn't let the app be put in $pasta, and nothing changed there."
  fi
  instalado=1
  atender_interrupcao
}

abrir() {
  local vez
  if open "$app" </dev/null 2>/dev/null; then
    for vez in 1 2 3 4 5 6 7 8 9 10; do
      ! esta_aberto || return 0
      sleep 1
    done
  fi
  parar "Ele está em $app, mas o Mac não o abriu. Se o Mac é de uma empresa, a regra pode ser dela." \
    "It is in $app, but the Mac didn't open it. If the Mac belongs to a company, that may be its rule."
}

atender_interrupcao() {
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 143' TERM
}

limpar() {
  local codigo=$?
  trap '' HUP INT TERM
  if [[ -n $temporaria ]]; then
    if ! desmontar || ! rm -rf "$temporaria"; then
      dizer "Sobrou o que foi baixado, em $temporaria." "What was downloaded is still in $temporaria." >&2
    fi
  fi
  [[ -z $ao_lado ]] || rm -rf "$ao_lado"
  ((instalado || ! pasta_criada)) || rmdir "$pasta" 2>/dev/null
  if ((codigo > 128 && ! instalado)); then
    dizer "Interrompido. Nada foi instalado." "Interrupted. Nothing was installed." >&2
  fi
  exit "$codigo"
}

principal() {
  versao='@VERSAO@'
  sha256='@SHA256@'
  tamanho_do_dmg='@TAMANHO_DO_DMG@'
  tamanho_do_app='@TAMANHO_DO_APP@'
  macos_minimo='@MACOS_MINIMO@'
  arquivo="APK-Runtime-$versao.dmg"
  endereco="https://github.com/waldirjunior/apk-runtime/releases/download/v$versao"
  protocolo=https
  nome="APK Runtime.app"
  identificador=apkruntime.instalador
  aplicativos=/Applications
  temporaria='' ao_lado='' pasta_criada=0 instalado=0 com_abertura=1
  # O resultado não depende do que a pessoa instalou por cima dos programas do macOS.
  PATH=/usr/bin:/bin:/usr/sbin:/sbin
  # --de-teste PASTA ENDEREÇO: um servidor deste computador no lugar do GitHub, PASTA/Aplicativos no lugar da
  # pasta do Mac, e os programas de PASTA/ferramentas antes dos do macOS.
  if [[ ${1:-} == --de-teste && $# -ge 3 && $3 =~ ^http://127\.0\.0\.1:[0-9]+$ ]]; then
    aplicativos="$2/Aplicativos" PATH="$2/ferramentas:$PATH" endereco="$3" protocolo=http
    shift 3
  fi
  idioma="$(idioma_do_mac)"
  case "$#${1:-}" in
    0) ;;
    1--sem-abrir | 1--no-open) com_abertura=0 ;;
    *)
      dizer "uso: instalar.sh [--sem-abrir]" "usage: instalar.sh [--no-open]" >&2
      exit 2
      ;;
  esac

  trap limpar EXIT
  atender_interrupcao
  conferir_o_mac
  escolher_a_pasta
  conferir_o_que_ja_ha
  conferir_o_espaco "$pasta"
  temporaria="$(mktemp -d "${TMPDIR:-/tmp}/instalar-apk-runtime.XXXXXX")" ||
    parar "O Mac não criou uma pasta temporária." "The Mac didn't create a temporary folder."
  dmg="$temporaria/$arquivo"
  # O mount diz o caminho sem links.
  volume="$(cd "$temporaria" && pwd -P)/volume"
  baixar
  montar
  copiar
  conferir_que_roda
  trocar
  dizer "Pronto: o APK Runtime $versao está em $app." "Done: APK Runtime $versao is in $app."
  ((! com_abertura)) || abrir
}

principal "$@"
