# Qualidade: testes, validação e definição de concluído

Vale para todos os Degraus. Cada arquivo em [`roadmap/`](roadmap/README.md) acrescenta o que é específico dele.

## Verificação local

Há uma integração contínua em Linux ([`linux.yml`](../.github/workflows/linux.yml)), que não compila nem roda o Runtime. A conferência que vale continua sendo a de um Mac: um comando único na raiz do repositório, a **verificação local**, que roda nesta ordem: formatação e lint, testes unitários, verificações automáticas de [`guardrails.md`](guardrails.md), testes de integração dos Degraus concluídos e relatório de uso de disco. A parte rápida (formatação, lint, guardrails) também roda no gancho de commit do git.

A parte rápida confere também que `host`, `shims`, `loader` e `nativo` compilam para Linux e Windows (`scripts/conferir-outros-sistemas`). Isso não executa nada nos dois sistemas.

A verificação local sai com erro na primeira falha, guarda a saída em `evidencias/` e respeita os limites de uso da máquina definidos na [preparação](roadmap/preparacao.md).

## Níveis de teste

| Nível | O que cobre | Onde roda | Quando |
|---|---|---|---|
| Unitário, Rust | Loader ELF, relocações, resolução de símbolos, cada tradução de ABI dos shims, remapeamento de caminhos, regras de instalar e atualizar, mapeamento de entrada | Verificação local | Toda mudança |
| Unitário, Java/Kotlin | Contrato de cada serviço falso e do provider de WebView: dada uma chamada, qual resposta | Verificação local; os que precisam do framework rodam dentro do Runtime | Toda mudança |
| Próprios do AOSP | Subconjunto dos testes do ART. Os do libcore não têm executor aqui: os patches dele são cobertos pelos testes do projeto | Verificação local | Mudança em `patches/` |
| Conformidade de shims | Uma biblioteca ELF de teste chama cada função implementada e compara com o valor esperado no Android | Verificação local | Mudança em shims |
| Integração por Degrau | O app do Degrau é instalado e executado sem janela visível; o teste confere marcadores de log, compara captura de tela e injeta entrada sintética | Verificação local | Toda mudança |
| Regressão da Escada | Os testes de integração de todos os Degraus já concluídos | Verificação local | Antes de marcar uma meta como concluída |
| Medição | Memória, CPU parado, abertura a frio, quadros por segundo | Este MacBook, sem outro trabalho pesado em execução | A partir do Degrau 3 |
| Conferência manual | O coordenador segue o roteiro do Degrau com o build local do commit registrado e mostra a saída ao dono do projeto | Este MacBook | Fim de cada Degrau |

## Regras de teste

- Todo código próprio novo vem com teste unitário na mesma mudança. Exceção só para cola que não pode ser exercitada fora do Runtime; nesse caso o teste de integração do Degrau precisa cobri-la, e a mudança diz isso.
- Tradução de ABI é testada por tabela: um caso por tipo, constante ou função traduzida, incluindo os limites (valor máximo, ponteiro nulo, buffer menor que o necessário).
- Teste de integração afirma por marcador de log emitido pelo app de teste, nunca por tempo de espera fixo.
- Captura de tela é comparada com tolerância declarada no teste. Atualizar a imagem de referência exige justificativa na mudança.
- Um teste que falha de forma intermitente é tratado como defeito do Runtime até prova em contrário. Não se repete até passar. A exceção é o teste que falhou depois de atravessar uma suspensão do Mac: a verificação o roda de novo uma única vez, com as duas execuções no log. Essa medida é por teste nos testes em Python e no `ctest`; no `cargo` ela é por executável de testes, e no Gradle, do comando inteiro. Nesses dois, a repetição não prova que o teste repetido atravessou a suspensão.
- A cobertura não tem número-alvo. O critério é: toda regra de [`guardrails.md`](guardrails.md) marcada com teste tem teste, e toda meta de Degrau tem a verificação que o arquivo dela descreve.

## Definição de concluído, comum a todas as metas

Uma meta (por exemplo, D2.3) está concluída quando:

1. A verificação descrita para ela no arquivo do Degrau passa na verificação local.
2. Os testes unitários do código novo existem e passam.
3. A regressão da Escada passa.
4. As verificações automáticas de [`guardrails.md`](guardrails.md) passam.
5. A mudança está no `main` do repositório oficial, por um pull request com o resultado da verificação local do commit.
6. O arquivo do Degrau foi atualizado: estado da meta e o que foi descoberto.

## Definição de concluído, comum a todos os Degraus

Um Degrau está concluído quando:

1. Todas as metas dele estão concluídas.
2. O teste de integração do Degrau passa em três execuções seguidas da verificação local.
3. As medições pedidas pelo Degrau estão registradas em `docs/medicoes/`.
4. As decisões tomadas no caminho que pedem ADR têm ADR; os termos novos estão no glossário.
5. O roteiro de conferência foi executado com o build do commit registrado, e a saída foi mostrada ao dono do projeto. Desde 2026-12-19 quem executa é o coordenador, por decisão do dono do projeto.
6. O registro de conclusão no fim do arquivo do Degrau está preenchido: data, commit, saída da verificação local, medições, resultado da conferência.

Itens 5 e 6 não podem ser cumpridos pelo agente que fez o trabalho do Degrau: são do coordenador. O aceite de ADRs, as licenças e os portões continuam sendo do dono do projeto.

## Validação

Cada Degrau tem duas validações, nesta ordem:

1. **Automática:** o teste de integração na verificação local. Produz log, captura de tela e, quando pedido, medições, guardados em `evidencias/<degrau>/`.
2. **Manual:** roteiro curto, escrito no arquivo do Degrau, que o coordenador segue, mostrando a saída ao dono do projeto. Cada passo tem resultado esperado observável.

## Medições

Um script único gera um arquivo por medição, com os mesmos campos sempre:

| Campo | Como é medido |
|---|---|
| Memória | Soma da pegada física do processo do app e dos auxiliares, 30 s depois de a tela estabilizar. É o que o app de fato ocupa: a memória residente conta páginas de arquivo que o sistema descarta, e variou de 124 a 177 MB sem mudança no app ([medição](medicoes/degrau-1.md)) |
| CPU parado | Média de 60 s com o app aberto e sem entrada |
| Abertura a frio | Do início do processo até o marcador de primeira tela, na primeira execução depois de reiniciar a máquina; mediana de três |
| Fluidez | Quadros por segundo durante uma rolagem e uma animação roteirizadas de 10 s |
| Processos residuais | Contagem de processos do Runtime 5 s depois de fechar o app |

As metas estão em [`plano.md`](plano.md). Medição fora da meta no Degrau 3 dispara os Degraus de otimização previstos no plano.

## Critério de parada

Cada Degrau tem prazo no arquivo dele. Ao passar do dobro, o trabalho para. O arquivo do Degrau recebe o estado em que parou, o que foi tentado e o que bloqueia, e o dono do projeto decide o replanejamento. Não há troca automática para outra arquitetura.
