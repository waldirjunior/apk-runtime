# Medições do Degrau 6

No MacBook do projeto (Apple M4, 10 núcleos, macOS 26). As medições finais da Primeira entrega (D6.12) entram aqui.

## 2026-12-23, a rede (D6.1 e D6.2)

Medido por `tests/degrau-6-primeira-entrega/medir_rede.py` ([`evidencias/degrau-6/medicoes-da-rede.txt`](../../evidencias/degrau-6/medicoes-da-rede.txt)), com outras frentes trabalhando na máquina: os tempos servem para comparar entre si.

| Medida | Resultado |
|---|---|
| CPU do `hello-rede` parado por 60 s, com um WebSocket com TLS aberto | 4 ms (0,01%) |
| Abertura de um programa curto com a confiança do Mac | 0,69 s (mediana de 9) |
| A mesma, sem ler a confiança do Mac | 0,56 s |

**A leitura da confiança custa de 0,12 a 0,14 s por abertura**, quase tudo a resposta do macOS; escrever as autoridades acontece só quando elas mudam. Uma das aberturas levou 18 s: era a primeira execução do pacote recém-compilado, e não se repetiu nas 14 seguintes.

A espera por rede não gasta CPU: a thread que acompanha a conectividade dorme até o macOS avisar uma mudança, e cada conexão do OkHttp dorme na leitura do socket.

Os avisos do kernel sobre endereços (`AF_ROUTE`), contados por 23 minutos com o Mac em uso: menos de 50, e nenhum era de endereço. É o que acorda a thread da rede além das mudanças de verdade.

## 2026-12-23, o pareamento e o terminal (D6.3 a D6.6)

O Orca Mobile oficial pareado com o servidor de teste, na janela de teste, com outras frentes trabalhando (carga de 15 a 30). As quatro primeiras linhas são de `tests/degrau-6-primeira-entrega/pareamento.py`, que as repete a cada execução; a memória e a CPU foram medidas à parte, uma vez.

| Medida | Resultado |
|---|---|
| Quadros por segundo da página, com cerca de 1.450 linhas de saída por segundo | 60 a 61 |
| Colunas do terminal com a janela de 360, 1000 e 1200 pontos | 43, 82 e 107 |
| Terminal de volta depois de a rede cair e voltar, com as conexões encerradas | 1,8 s |
| Terminal de volta depois de a rede dar lugar a outra, com outro endereço | 1,8 s |
| Terminal de volta depois de o servidor reiniciar | 1,6 s |
| Terminal de volta depois de 20 s com o servidor ou o app parado | 0,3 a 0,6 s |
| Memória com o terminal aberto, somando o app e os auxiliares | 451 MB (meta: 700 MB) |
| CPU com o terminal aberto e parado, em 25 s | de 1,0% a 4,6% de um núcleo, com o mesmo trabalho: 47 milhões de instruções por segundo no app (**meta: 1%**) |
| A mesma, com a janela coberta | 0,2% |

A CPU parada foi remedida no mesmo dia, com a máquina quieta. A porcentagem muda com a frequência do núcleo, e por isso valem as instruções. O valor anterior, 3,9%, incluía a thread que dirige o app no teste. A conta por processo e por thread está no [relatório do pareamento](../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada).

A meta de 1% desta tabela era a de então. A de hoje, de até 25 milhões de instruções por segundo, vale para o app parado na tela inicial ([plano](../plano.md#5-orçamento-de-desempenho)).

## 2026-12-24, no Mac do dono do projeto, com o Orca dele

Medido pelo coordenador no app instalado e em uso, no Runtime do commit `f9dd045`, com o interpretador de antes do nterp. É uma leitura avulsa, sem roteiro.

| Medida | Resultado |
|---|---|
| Memória logo depois de parear, somando o app e os auxiliares | 547 MB (meta: 700 MB) |
| Só o app, logo depois de parear | 391 MB |
| Só o app, mais tarde | 342 MB |
| CPU só do app, com o terminal aberto | de 15% a 17% de um núcleo |

A amostra do processo mostra essa CPU repartida entre a composição da página, a GPU do CEF, a thread principal, o JavaScript do React Native e a thread de interface. Os testes medem o terminal parado e a saída contínua, e não esse uso.
