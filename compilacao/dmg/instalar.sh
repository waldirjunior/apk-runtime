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
# no fim, também se algo falhar. Se o Mac desligar no meio, sai quando ele rodar de novo.
#
#   instalar.sh [--sem-abrir]
#
# Installs APK Runtime @VERSAO@ on this Mac.
#
# It downloads this version's DMG, checks its SHA-256, copies APK Runtime.app to the Applications folder and
# opens it. If you can't write there, it uses the Applications folder inside your home folder. It asks for no
# password, changes no Mac setting and leaves the apps installed by the APK Runtime alone. What it downloaded
# is deleted at the end, also when something fails. If the Mac shuts down halfway, it is deleted the next time
# this runs.
#
#   instalar.sh [--no-open]
#
# Tudo está num bloco, que o bash só começa depois de ler a última linha: um download cortado não executa a
# metade que chegou.
{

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

  # O caminho como o macOS o diz: sem links, e com a caixa e os acentos que estão no disco. O pwd do bash não
  # acerta estes dois.
  caminho_de() {
    cd -- "$1" 2>/dev/null && /bin/pwd -P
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
    # Sem ela, a pasta pessoal de aplicativos seria a do Mac.
    [[ ${HOME:-} == /* ]] ||
      parar "A variável HOME não diz qual é a sua pasta pessoal. Abra outro Terminal e rode de novo." \
        "The HOME variable doesn't say which folder is your home. Open another Terminal and run this again."
  }

  # Uma execução de cada vez neste Mac. A trava é na pasta Aplicativos já aberta, não deixa arquivo, e o macOS a
  # solta quando a execução acaba, também se ela for morta.
  pegar_a_vez() {
    [[ -r $aplicativos && -x $aplicativos ]] ||
      parar "Não dá para ler a pasta $aplicativos." "The folder $aplicativos can't be read."
    exec 9<"$aplicativos"
    # Só o 1 diz que outra a tem. Um disco que não sabe travar não impede a instalação, mas sem a trava o que
    # parece sobra pode ser de uma execução viva.
    perl -MErrno=EWOULDBLOCK -MFcntl=:flock \
      -e 'flock(STDIN, LOCK_EX | LOCK_NB) or exit($! == EWOULDBLOCK)' <&9 2>/dev/null
    case $? in
      0) com_a_vez=1 ;;
      1)
        parar "Outra instalação do APK Runtime está em andamento neste Mac. Espere ela acabar e rode de novo." \
          "Another installation of the APK Runtime is running on this Mac. Wait for it to finish and run this again."
        ;;
    esac
  }

  # e_sobra PASTA NOME NOME: se uma execução morta no meio a deixou. Ela é desta pessoa, não é um link, e só tem
  # dentro itens com um desses nomes. O nome da pasta não basta: ela pode ser da pessoa.
  e_sobra() {
    local item
    [[ -d $1 && ! -L $1 && -O $1 && -r $1 && -x $1 ]] || return 1
    for item in "$1"/* "$1"/.[!.]* "$1"/..?*; do
      # shellcheck disable=SC2053 # os nomes são padrões
      [[ ! -e $item && ! -L $item || ${item##*/} == $2 || ${item##*/} == $3 ]] || return 1
    done
  }

  arrumar_o_que_sobrou() {
    local sobra
    for sobra in "${TMPDIR:-/tmp}"/instalar-apk-runtime.??????; do
      if e_sobra "$sobra" 'APK-Runtime-*.dmg' volume && sobra="$(caminho_de "$sobra")"; then
        # Fora do disco montado, não há nada no volume que o script tenha posto.
        esta_montado "$sobra/volume" || e_sobra "$sobra/volume" '' '' || [[ ! -e $sobra/volume ]] || continue
        apagar_a_temporaria "$sobra"
      fi
    done
    for sobra in "$aplicativos"/.apk-runtime.?????? "$HOME/Applications"/.apk-runtime.??????; do
      ! e_sobra "$sobra" "$nome" velho.app || arrumar_a_troca "$sobra"
    done
  }

  # arrumar_a_troca SOBRA: se a troca parou entre tirar o app velho e pôr o novo, o velho volta.
  arrumar_a_troca() {
    local velho="$1/velho.app" lugar="${1%/*}/$nome"
    if [[ (-e $velho || -L $velho) ]] && ! eh_o_nosso "$velho"; then
      dizer "Uma instalação anterior parou no meio e deixou um app que não dá para reconhecer. Ele fica em \
$velho." \
        "An earlier installation stopped halfway and left an app that can't be recognised. It stays in $velho." >&2
      return
    fi
    if [[ -e $velho ]] && ! eh_o_nosso "$lugar"; then
      [[ ! -e $lugar && ! -L $lugar ]] || return
      if ! mv -f "$velho" "$lugar" 2>/dev/null; then
        dizer "Uma instalação anterior parou no meio, e o Mac não deixou devolver o seu APK Runtime. Ele está em \
$velho." \
          "An earlier installation stopped halfway, and the Mac didn't let your APK Runtime be put back. It is in \
$velho." >&2
        return
      fi
      dizer "Uma instalação anterior parou no meio: o APK Runtime que estava em ${1%/*} voltou para lá." \
        "An earlier installation stopped halfway: the APK Runtime that was in ${1%/*} is back there."
    fi
    apagar_a_troca "$1"
  }

  # O app velho que já não faz falta perde esse nome antes de sair: se a limpeza for morta no meio, o que sobrar
  # dele não é tomado por um app a guardar.
  apagar_a_troca() {
    if [[ -e $1/velho.app ]]; then
      apagar "$1/$nome"
      mv -f "$1/velho.app" "$1/$nome" 2>/dev/null
    fi
    apagar "$1"
  }

  # Um app antigo pode ter uma pasta em que nem o dono escreve.
  apagar() {
    rm -rf "$1" 2>/dev/null || { chmod -R u+rwX "$1" && rm -rf "$1"; } 2>/dev/null ||
      dizer "Não deu para apagar $1." "Couldn't delete $1." >&2
  }

  apagar_a_temporaria() {
    if desmontar "$1/volume"; then
      apagar "$1"
    else
      dizer "Sobrou o que foi baixado, em $1." "What was downloaded is still in $1." >&2
    fi
  }

  # Onde a pessoa pode escrever. Quem já o tem só na pasta pessoal fica com ele lá, e não com dois. Quem não pode
  # trocar o que está na do Mac fica com dois, e o script diz.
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
    # É pelo caminho sem links que o macOS diz quais apps estão abertos.
    pasta="$(caminho_de "$pasta")"
    app="$pasta/$nome"
  }

  eh_o_nosso() {
    local achado
    achado="$(plutil -extract CFBundleIdentifier raw -o - "$1/Contents/Info.plist" 2>/dev/null)"
    [[ ! -L $1 && $achado == "$identificador" ]]
  }

  esta_aberto() {
    # Sem um idioma em UTF-8, o ps troca os acentos por códigos.
    LC_ALL=en_US.UTF-8 ps -axww -o command= | programa="$app/Contents/MacOS/janela" awk '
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
    local disco livres disco_do_app livres_do_app
    local para_baixar=$((tamanho_do_dmg / 1000)) para_o_app=$((tamanho_do_app * 11 / 10000))
    read -r disco livres <<<"$(disco_de "$temporaria")"
    read -r disco_do_app livres_do_app <<<"$(disco_de "$pasta")"
    if [[ $disco == "$disco_do_app" ]]; then
      para_o_app=$((para_o_app + para_baixar))
    elif ((livres < para_baixar)); then
      falta_espaco "$temporaria" "$para_baixar" "$livres"
    fi
    ((livres_do_app >= para_o_app)) || falta_espaco "$pasta" "$para_o_app" "$livres_do_app"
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
    # O ~/.curlrc vale, porque é onde muita gente põe o proxy da empresa. Ele não pode é mudar o que é gravado.
    curl --fail --location --show-error --no-include "$andamento" --proto "=$protocolo" --proto-redir "=$protocolo" \
      --connect-timeout 30 --speed-limit 1000 --speed-time 60 --max-filesize "$tamanho_do_dmg" \
      --output "$dmg" "$endereco/$arquivo" </dev/null && [[ -f $dmg ]] ||
      parar "O download não terminou, e nada foi instalado. Confira a internet e rode de novo." \
        "The download didn't finish, and nothing was installed. Check your connection and run this again."
    [[ $(shasum -a 256 <"$dmg" | cut -c 1-64) == "$sha256" ]] ||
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
      trap '' HUP INT QUIT TERM
      # O SHA-256 já conferiu a imagem inteira. O hdiutil não recebe a trava, que um ajudante dele prenderia
      # enquanto o disco existisse. Quem a segura até a montagem acabar, mesmo com o script morto, é este
      # subshell: por isso não há um exec aqui, que no bash 3.2 ainda deixaria uma cópia dela aberta.
      hdiutil attach -quiet -readonly -noverify -nobrowse -noautoopen -mountpoint "$volume" "$dmg" \
        </dev/null 9<&- || exit 1
    ) || parar "O Mac não montou o arquivo baixado, e nada foi instalado." \
      "The Mac couldn't mount the downloaded file, and nothing was installed."
  }

  # Um disco montado tem outro número que a pasta em que está. O nome dele na saída do mount pode vir escrito de
  # outro jeito.
  esta_montado() {
    [[ -d $1 && $(stat -f %d "$1") != $(stat -f %d "${1%/*}") ]]
  }

  desmontar() {
    local vez
    for vez in 1 2 3 4 5 6; do
      esta_montado "$1" || return 0
      # Um antivírus pode segurar o volume por segundos.
      ((vez == 1)) || sleep 1
      hdiutil detach -quiet "$1" </dev/null 2>/dev/null
    done
    esta_montado "$1" || return 0
    hdiutil detach -quiet -force "$1" </dev/null 2>/dev/null
    ! esta_montado "$1"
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
    if ! ao_lado="$(mktemp -d "$pasta/.apk-runtime.XXXXXX" 2>/dev/null)" ||
      ! cp -R "$volume/$nome" "$ao_lado/" 2>/dev/null; then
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
    trap '' HUP INT QUIT TERM
    if [[ -e $app ]]; then
      mv -f "$app" "$velho" 2>/dev/null ||
        parar "O Mac não deixou trocar o app em $pasta, e ele ficou como estava." \
          "The Mac didn't let the app in $pasta be replaced, and it was left as it was."
    fi
    if ! mv -f "$ao_lado/$nome" "$app" 2>/dev/null; then
      if [[ -e $velho ]] && ! mv -f "$velho" "$app" 2>/dev/null; then
        apagar "$ao_lado/$nome"
        ao_lado=''
        parar "O Mac não deixou pôr o app novo em $pasta nem devolver o de antes, que está em $velho. Rode de novo \
para ele voltar, ou mova-o você." \
          "The Mac didn't let the new app be put in $pasta, nor the old one be put back. The old one is in $velho. \
Run this again to bring it back, or move it yourself."
      fi
      parar "O Mac não deixou pôr o app em $pasta, e nada mudou lá." \
        "The Mac didn't let the app be put in $pasta, and nothing changed there."
    fi
    instalado=1
    atender_interrupcao
  }

  abrir() {
    local vez
    if open "$app" </dev/null 2>/dev/null 9<&-; then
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
    trap 'exit 131' QUIT
    trap 'exit 143' TERM
  }

  limpar() {
    local codigo=$?
    trap '' HUP INT QUIT TERM
    [[ -z $temporaria ]] || apagar_a_temporaria "$temporaria"
    [[ -z $ao_lado ]] || apagar_a_troca "$ao_lado"
    ((instalado || ! pasta_criada)) || rmdir "$pasta" 2>/dev/null
    if ((codigo > 128 && ! instalado)); then
      dizer "Interrompido. Nada foi instalado." "Interrupted. Nothing was installed." >&2
    fi
    exit "$codigo"
  }

  principal() {
    # O SHELLOPTS da pessoa pode ligar estas, e cada uma mudaria o que o script faz.
    set +e +f +u +o pipefail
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
    temporaria='' ao_lado='' pasta_criada=0 instalado=0 com_abertura=1 com_a_vez=0
    # O resultado não depende do que a pessoa instalou por cima dos programas do macOS.
    PATH=/usr/bin:/bin:/usr/sbin:/sbin
    # O shasum é um programa em Perl, e as três primeiras o mandam carregar módulos de outro.
    unset PERL5LIB PERLLIB PERL5OPT GREP_OPTIONS CDPATH
    # O app na pasta do Mac é para todas as contas dele.
    umask 022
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
    pegar_a_vez
    ((! com_a_vez)) || arrumar_o_que_sobrou
    escolher_a_pasta
    conferir_o_que_ja_ha
    temporaria="$(mktemp -d -- "${TMPDIR:-/tmp}/instalar-apk-runtime.XXXXXX" 2>/dev/null)" ||
      parar "O Mac não criou uma pasta temporária em ${TMPDIR:-/tmp}." \
        "The Mac didn't create a temporary folder in ${TMPDIR:-/tmp}."
    temporaria="$(caminho_de "$temporaria")"
    dmg="$temporaria/$arquivo"
    volume="$temporaria/volume"
    conferir_o_espaco
    baixar
    montar
    copiar
    conferir_que_roda
    trocar
    dizer "Pronto: o APK Runtime $versao está em $app." "Done: APK Runtime $versao is in $app."
    if [[ ! $app -ef "$aplicativos/$nome" ]] && eh_o_nosso "$aplicativos/$nome"; then
      dizer "Há outro APK Runtime em $aplicativos, que a sua conta não pode trocar: use o de $pasta." \
        "There is another APK Runtime in $aplicativos, which your account can't replace: use the one in $pasta."
    fi
    ((! com_abertura)) || abrir
  }

  principal "$@"
}
