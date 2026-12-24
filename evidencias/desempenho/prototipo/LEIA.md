# O protótipo do nterp e do JIT

O que falta para refazer as medidas de [`desempenho-do-java.md`](../../../docs/pesquisa/desempenho-do-java.md). Nada daqui entra no build. Os programas são `.txt` porque são registro, e não código do projeto; `<raiz>` é a pasta da árvore.

| Arquivo | O que é |
|---|---|
| `art.patch` | As mudanças no ART, sobre a árvore de `scripts/compilar-art` sem o patch `art/0066`, que vem junto na primeira versão dele, a que decidia pelo carregador |
| `compilacao.patch` | As mudanças em `compilacao/`: o nterp, a `vixl` e o `libart-compiler` no build |
| `gerar-nterp.txt` | Python. Gera o nterp e o converte para o formato do macOS |
| `sem-desmontador.txt` | C. O lugar do desmontador, que o compilador pede e o protótipo não tem |
| `pacote.txt` | Bash. O pacote do Runtime com a `libart` do protótipo |
| `rodar-testes.txt` | Python. Os 90 testes do ART num modo: `nterp`, `jit` ou `tudo`, que compila cada método na primeira chamada |
| `vinte-batidas.txt` | Bash. O pacote com 20 batidas por segundo |
| `framework-sem-rastreamento.txt` | Python. O `framework.jar` sem as chamadas de rastreamento de `MessageQueue` e `Looper` |

As opções da VM: `-Xusejit:true -XX:DumpJITInfoOnShutdown` para só o nterp, `-Xusejit:true` para o JIT e `-Xusejit:true -Xjitthreshold:0` para compilar tudo.
