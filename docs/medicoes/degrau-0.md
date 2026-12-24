# Medições do Degrau 0

Tempo e pico de memória do conjunto DEX de D0.1 e do subconjunto dos testes do ART, no MacBook do projeto (Apple M4, 10 núcleos, macOS 26), com os limites de uso da máquina (6 núcleos, nice 10, QoS utility). Pedido pela validação manual 4 do [Degrau 0](../roadmap/degrau-0-art-macos.md); sem meta neste Degrau. A partir do Degrau 3, medições de desempenho do Runtime seguem o orçamento de [`plano.md`](../plano.md) e ficam nesta pasta.

## 2026-12-19, meta D0.7

Medido por `tests/degrau-0-art-macos/medir-testes.sh` ([`evidencias/degrau-0/d0.7-medicoes.txt`](../../evidencias/degrau-0/d0.7-medicoes.txt), com o tempo de cada teste), sobre o commit `0380bcf` com as mudanças da D0.7. ART só em interpretador (`-Xint`, sem JIT), sem imagem de boot. Pico de memória é a maior memória residente entre os processos da carga (`/usr/bin/time -l`).

| Carga | Parede | Núcleos (média) | Pico de memória |
|---|---|---|---|
| Conjunto DEX de D0.1, 9 programas em sequência, pelo teste da verificação local | 18,0 s | 0,16 | 261 MB (a coleta de lixo, com `-Xmx256m`) |
| Subconjunto do ART, frio: 90 run-tests compilados do zero (`javac` e `d8`) e rodados, e 28 arquivos de gtest | 88,0 s | 3,54 | 513 MB |
| Subconjunto do ART, quente: os mesmos 118 testes, run-tests já compilados | 50,0 s | 2,57 | 315 MB |

No conjunto DEX, cada programa leva de 0,22 a 1,42 s e chega a 72 MB de memória residente, salvo a coleta de lixo, 274 MB ([`evidencias/degrau-0/d0.6-tempo-e-memoria.txt`](../../evidencias/degrau-0/d0.6-tempo-e-memoria.txt), D0.6); os 18 s do teste incluem o `unittest` do Python e o disco frio logo depois do build. No subconjunto, os testes rodam 6 ao mesmo tempo; os mais lentos são `175-alloc-big-bignums` (31,5 s), `053-wait-some` (15,6 s, espera por desenho) e `084-class-init` (10,3 s); os 28 arquivos de gtest somam menos de 3 s.

Na verificação local completa, com `saida/` já compilada, a etapa de testes unitários levou 63 s (136 testes), contra 27 s na D0.6 (133 testes); a verificação inteira, 108 s. O build do ART do zero levou 408 s de parede (31 s preparando a árvore, 24 s configurando e 353 s compilando), dos quais os gtests do libartbase são cerca de 94 s de CPU somados das tarefas do Ninja, perto de 4% do total.

## 2026-12-19, conferência do Degrau

Medido pelo mesmo script na conferência de fechamento, sobre o commit `363747b`, já com o pacote do Runtime e a libc de fachada do Degrau B ([ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md)).

| Carga | Parede | Núcleos (média) | Pico de memória |
|---|---|---|---|
| Conjunto DEX de D0.1, 9 programas em sequência | 5,0 s | 0,58 | 124 MB |
| Subconjunto do ART, frio | 87,0 s | 3,46 | 453 MB |
| Subconjunto do ART, quente | 53,0 s | 2,29 | 296 MB |

O conjunto DEX caiu de 261 MB para 124 MB de pico porque o heap não fica mais inteiro residente (`patches/art/0030`). As amostras de uso de CPU do subconjunto chegaram a 7,3 núcleos por instantes (p95 de 6,0), com a média dentro do limite de 6.
