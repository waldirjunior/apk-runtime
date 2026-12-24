# Medições do estudo do Windows

Sustentam [`docs/pesquisa/windows.md`](../../docs/pesquisa/windows.md). Fora do produto, e nada aqui rodou no Windows.

| Arquivo | O que é |
|---|---|
| [`resultados.txt`](resultados.txt) | As saídas |
| [`art_em_elf.py`](art_em_elf.py) | Compila o ART e o libcore pelos `Android.bp`, em ELF ou em PE, liga o `libart.so` e lista o que falta |
| [`tls/bionic/tls.h`](tls/bionic/tls.h) | A thread atual sem o `fs` |
| [`inclusoes.json`](inclusoes.json) | As pastas de inclusão de cada módulo do ART e do libcore, tiradas do build do Mac: caminhos, sem código. Serve de `compdb.json` onde não há esse build |
| [`compilar.py`](compilar.py) | O mesmo para as bibliotecas gráficas, pela lista do macOS e só na sintaxe |
| [`instrucoes.py`](instrucoes.py) | As leituras de `fs`, a zona vermelha e as instruções especiais nas bibliotecas do APK |
| [`canario.c`](canario.c) | Carrega a `libsodium.so` x86_64 do APK num processo do macOS, com o canário trocado |
| [`baixos.c`](baixos.c) | Quanto dos 4 GiB baixos um processo x86_64 tem livre sob o Rosetta |
| [`travessia.rs`](travessia.rs) | O que o compilador Rust gera ao trocar de convenção nas duas direções |
| [`baixar.sh`](baixar.sh) | O que os experimentos usam e o projeto não tem |

## Como repetir

Precisa do build do ART (`scripts/compilar-art`) e do NDK. São cerca de 700 objetos por variante: rode com a trava de trabalho pesado.

```sh
evidencias/windows/baixar.sh
ninja -C saida/art/build -t compdb | sed '/^ninja: /d' > saida/windows/compdb.json
art=evidencias/windows/art_em_elf.py
python3 $art compilar elf 5 saida/windows/elf
python3 $art ligar saida/windows/elf
python3 $art libc saida/windows/elf
python3 $art segmentos saida/windows/elf
python3 $art compilar elf 5 saida/windows/sem-fs sem-fs      # e ligar e segmentos nesta pasta
python3 $art compilar pe 5 saida/windows/pe com-uint
clang -arch x86_64 -O1 -w -o saida/windows/canario evidencias/windows/canario.c
saida/windows/canario CAMINHO/libsodium.so        # com um segundo argumento, não troca o canário, e cai
clang -arch x86_64 -Wl,-pagezero_size,0x1000 -o saida/windows/baixos evidencias/windows/baixos.c
```

O `cargo check` dos crates e a `travessia.rs` usam a biblioteca padrão do Rust 1.92.0 para `x86_64-pc-windows-gnullvm`, baixada à parte. A marca da pilha protegida nos binários do CEF sai do `llvm-readobj --coff-debug-directory`.

## Sem o build do Mac

O `art_em_elf.py` usa duas coisas de `saida/art`: as pastas de inclusão e o código das flags do `aconfig`. As duas se obtêm sem Mac, e o resultado é o mesmo do estudo ([conferido](../linux/ponto-de-partida.txt), ainda no Mac). O `compilar` precisa também do caminho do NDK da máquina, na linha do script que começa com `NDK =`.

```sh
mkdir -p saida/windows
cp evidencias/windows/inclusoes.json saida/windows/compdb.json
flags() {
  valores=()
  for release in ap3a ap4a bp1a bp2a bp3a bp4a; do
    valores+=(--valores "fontes/aosp/build/release/aconfig/$release/$2")
  done
  python3 -I compilacao/ferramentas/aconfig.py cc --declaracoes "fontes/aosp/$3" "${valores[@]}" \
    --saida "saida/art/build/gerado/aconfig/$1"
}
flags art-aconfig-flags-lib com.android.art.flags art/build/flags/art-flags.aconfig
flags art-aconfig-rw-flags-lib com.android.art.rw.flags art/build/flags/art-rw-flags.aconfig
flags libcore-aconfig-flags-native-lib com.android.libcore libcore/libcore.aconfig
```
