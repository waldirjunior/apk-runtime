# Degrau 0: conferência manual

Roteiro para conferir no MacBook, uma vez, as validações manuais 1, 2 e 4 do [Degrau 0](degrau-0-art-macos.md). A validação 3 (o conjunto no ART do apksim) não é possível: o ART do apksim é de outra versão e recusa o boot classpath do Android 16 (ver a meta D0.3b no arquivo do Degrau).

Todos os comandos rodam na raiz do repositório, num terminal. Cada um já respeita os limites de uso da máquina; não é preciso fechar outros programas.

```sh
cd apk-runtime
```

## 1. Verificação local a partir de uma árvore limpa

```sh
git status --short
./verificar
```

O que ver:

- `git status --short` não imprime nada (árvore limpa). Se imprimir, a verificação ainda roda, mas o cabeçalho dela diz "Árvore: com mudanças sobre o commit".
- A última linha da verificação é `VERIFICAÇÃO LOCAL VERDE`. No meio, a etapa "Scripts: unittest" termina com `OK` depois de `Ran 183 tests`, e a etapa "Processos residuais (G3)" diz `nenhum processo da verificação ficou vivo`.
- A saída fica também em `evidencias/verificacao-local.log`.

Quanto leva: cerca de 3 minutos e meio com `saida/` já compilada (medido: 3 min 29 s). Se `saida/art/` não existir, ou se algum patch mudou desde o último build, a verificação recompila o ART do zero, agora com a base da pilha gráfica do Degrau B: a verificação inteira leva cerca de 17 minutos (medido: 16 min 36 s, dos quais 10 min 47 s do build nativo com a árvore refeita, antes do pacote do Runtime; o build nativo com o boot classpath, o framework e o pacote levou depois 10 min 4 s). Numa cópia do repositório sem `saida/` (os casos de violação refeitos na D0.7), a verificação inteira levou cerca de 15 minutos; na primeira vez numa máquina, ela também baixa as dependências do Gradle e do cargo.

## 2. Conjunto DEX à mão

```sh
tests/degrau-0-art-macos/rodar-conjunto-dex.sh conferencia-manual.txt
scripts/executar-art --raiz-leitura /data/local/tmp/teste="$PWD/saida/dex-testes" -Xmx64m \
  -cp /data/local/tmp/teste/dex-testes.jar dextestes.ClassesEHeranca; echo "código de saída: $?"
rm evidencias/degrau-0/conferencia-manual.txt
```

O que ver:

- O primeiro comando lista os 10 programas (o décimo, `AbiJni`, entrou no Degrau B, na B.6), cada um com `passa`, e termina com `10 de 10 programas com a saída esperada`. "passa" quer dizer código de saída 0 e saída igual, byte a byte, à esperada em `apps/dex-testes/esperado/`, que termina no marcador do programa.
- O segundo roda um programa sozinho: a última linha da saída é `MARCADOR d0 classes-e-heranca`, seguida de `código de saída: 0`. Linhas de log começadas por data na saída de erro (`I dalvikvm`, `W dalvikvm`) são normais. Os outros nove se rodam do mesmo jeito, trocando a classe pelo nome em `apps/dex-testes/programas.json`. `scripts/executar-art` roda o pacote do Runtime que a verificação monta em `saida/pacote/`, e a VM só recebe caminhos do Android ([ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md)): `--raiz-leitura` mostra a pasta `saida/dex-testes` em `/data/local/tmp/teste`, e um caminho do hospedeiro no `-cp` dá `ClassNotFoundException`. `Arquivos` pede uma pasta vazia como argumento, mostrada para leitura e escrita (`--raiz /data/local/tmp/vazia="$(mktemp -d)"` antes de `-Xmx64m`, e o argumento `/data/local/tmp/vazia`), e `Jni` e `AbiJni`, o caminho `/data/local/tmp/teste/libdextestes_jni.dylib`.
- O terceiro apaga o arquivo que o primeiro gravou, para a árvore voltar a ficar limpa.

Quanto leva: menos de 30 segundos.

## 4. Tempo total e pico de memória

```sh
tests/degrau-0-art-macos/medir-testes.sh
git diff --stat evidencias/degrau-0/d0.7-medicoes.txt
```

O que ver:

- Três linhas de medida, `conjunto-dex`, `subconjunto-frio` e `subconjunto-quente`, cada uma com o tempo de parede e a média de núcleos, seguidas do pico de memória residente; depois, o tempo de cada um dos 118 testes do subconjunto e `118 de 118 testes passam`.
- Os valores devem ficar perto dos registrados em [`docs/medicoes/degrau-0.md`](../medicoes/degrau-0.md): conjunto DEX em cerca de 18 s e 261 MB; subconjunto frio em cerca de 90 s e 513 MB; quente em cerca de 50 s e 315 MB. Nenhuma linha começa com `FALHA` (a medida falha se a média passar de 6 núcleos).
- O script regrava `evidencias/degrau-0/d0.7-medicoes.txt`. Para guardar a medida desta conferência, faça commit do arquivo; para descartá-la, `git checkout evidencias/degrau-0/d0.7-medicoes.txt`.

Quanto leva: cerca de 2 minutos e meio.
