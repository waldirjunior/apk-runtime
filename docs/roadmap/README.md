# Roadmap

A Escada da Primeira entrega, um arquivo por Degrau. Cada arquivo é escrito para virar goals: as metas são unidades com resultado verificável, e a definição de concluído é uma lista que se confere item a item.

## Sequência

```
Preparação ─▶ Degrau 0 ─▶ Degrau B ─▶ Degrau 1 ─▶ Degrau 2 ─▶ Degrau 3 ─▶ Degrau 5 ─▶ Degrau 6
                                          └──────▶ Degrau 4 (WebView) ────────────────────┘
```

O build, os testes e a execução no macOS acontecem num Mac, e os do Windows e do Linux, num PC. O código entra em `main` por pull request, depois da verificação num Mac. Há uma integração contínua em Linux, que não compila nem roda o Runtime: a conferência que vale é a do Mac.

| Degrau | Arquivo | App | Prazo | Estado |
|---|---|---|---|---|
| Preparação | [`preparacao.md`](preparacao.md) | nenhum | 1 a 2 semanas | Concluído (conferência manual pendente) |
| 0 | [`degrau-0-art-macos.md`](degrau-0-art-macos.md) | DEX de teste | 12 semanas | Concluído em 2026-12-19 |
| B | [`degrau-b-framework-sem-janela.md`](degrau-b-framework-sem-janela.md) | App Kotlin mínimo, sem janela | 4 semanas | Concluído em 2026-12-19 |
| 1 | [`degrau-1-app-kotlin-em-janela.md`](degrau-1-app-kotlin-em-janela.md) | App Kotlin mínimo | 3 semanas | Concluído em 2026-12-22 |
| 2 | [`degrau-2-biblioteca-nativa.md`](degrau-2-biblioteca-nativa.md) | App com JNI via SoLoader | 4 semanas | Concluído em 2026-12-23 |
| 3 | [`degrau-3-react-native.md`](degrau-3-react-native.md) | Template React Native 0.88 | 4 semanas | Em andamento |
| 4 | [`degrau-4-webview.md`](degrau-4-webview.md) | App mínimo de WebView | 4 semanas | Concluído em 2026-12-24 |
| 5 | [`degrau-5-orca-tela-inicial.md`](degrau-5-orca-tela-inicial.md) | Orca Mobile | 3 semanas | Em andamento |
| 6 | [`degrau-6-primeira-entrega.md`](degrau-6-primeira-entrega.md) | Orca Mobile | 4 semanas | Em andamento |
| J | [`degrau-j-java-mais-rapido.md`](degrau-j-java-mais-rapido.md), otimização pedida no portão P4 | Orca Mobile | a fechar na DJ.6 | Em andamento |
| I | [`degrau-i-instalador.md`](degrau-i-instalador.md), o app para baixar, com janela ([ADR 0049](../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md)) | `hello-kotlin` e Orca Mobile | a fechar | Em andamento |

Os prazos são estimativa. Em sequência, somam de 7 a 10 meses, depois da revisão do Degrau 0 no portão P2. Cada Degrau para ao passar do dobro do prazo dele (Critério de parada).

## Portões

Pontos em que o trabalho só continua com decisão do dono do projeto.

| Portão | Quando | O que se decide |
|---|---|---|
| P1 | Fim da preparação | Origem do framework Android e o que ela permite redistribuir; licenças de dados e do libcore |
| P2 | Fim da primeira semana do Degrau 0 | Tamanho do trabalho de porte, com o inventário em mãos: seguir, ou ir para o plano B (HotSpot) |
| P3 | Fim do Degrau 2 | App Sandbox ou perfil de sandbox próprio |
| P4 | Fim do Degrau 3 | Seguir ou parar; se as medições pedem os Degraus de otimização (imagem de boot AOT, Skia sobre Metal) antes do Degrau 5 |
| P5 | Degrau 5 concluído | Abertura da conta Apple Developer |
| P6 | Fim do Degrau 6 | Aceite da Primeira entrega |

## Como ler um arquivo de Degrau

| Seção | Para que serve |
|---|---|
| Objetivo | Uma frase. É o resultado, não a atividade. |
| Depende de | O que precisa estar concluído antes de o Degrau fechar. Para começar uma meta, basta o que ela usa: ver [Frentes em paralelo](#frentes-em-paralelo). |
| App do Degrau | O app da Escada e o que ele exercita. |
| Metas | Unidades de trabalho com resultado e verificação. Cada uma é candidata a um goal. |
| Fora do escopo | O que não se faz neste Degrau, mesmo que pareça próximo. |
| Testes unitários | O que precisa de teste unitário neste Degrau. |
| Validação | O teste de integração na verificação local e o roteiro manual. |
| Guardrails do Degrau | Regras específicas, além de [`guardrails.md`](../guardrails.md). |
| Definição de concluído | Lista específica, além da comum em [`qualidade.md`](../qualidade.md). |
| Riscos e saída | O que pode travar e o que se faz. |
| Registro de conclusão | Preenchido no fim, com a evidência. |

## Como transformar uma meta em goal

Um goal é uma meta, ou um grupo pequeno de metas do mesmo Degrau que só fazem sentido juntas. Ele carrega:

- **Resultado:** o texto da coluna "Resultado" da meta.
- **Condição de término:** a coluna "Verificação" da meta, mais a definição de concluído comum a todas as metas em [`qualidade.md`](../qualidade.md).
- **Limites:** [`guardrails.md`](../guardrails.md), os guardrails do Degrau e a seção "Fora do escopo".
- **Parada:** o Critério de parada do Degrau, e os portões desta página.
- **Onde registrar:** o arquivo do Degrau, na linha da meta.

Regras para a iteração de ponta a ponta:

1. Um goal não começa antes de as metas das quais depende estarem concluídas. A dependência é de meta para meta, não de Degrau para Degrau.
2. A ordem das metas dentro do Degrau é a da tabela, salvo quando o arquivo diz que duas podem andar juntas.
3. O que um goal descobrir e mudar o desenho vai para o arquivo do Degrau e, se couber, para um ADR, antes do goal seguinte.
4. Um goal termina com a verificação local verde, a evidência guardada e a meta marcada. Só o Degrau inteiro pede a conferência do dono do projeto.
5. Vários goals andam ao mesmo tempo, cada um na própria árvore, e um trabalho pesado por vez roda na máquina, que é a mesma que o dono do projeto usa. Uma trava comum a todas as árvores garante isso.

## Frentes em paralelo

Desde 2026-12-22, por decisão do dono do projeto, várias frentes trabalham ao mesmo tempo, cada uma numa árvore do git (`git worktree`) e no próprio branch. As de 2026-12-23:

| Frente | Metas | ADRs | Patches |
|---|---|---|---|
| React Native | Degrau 3 | 0032 a 0036 | 0065 a 0074 |
| Orca Mobile | Degrau 5 | 0037 a 0041 | 0075 a 0084 |
| Rede | Rede do Degrau 6, a partir da D6.1 | 0042 a 0046 | 0085 a 0094 |

As da primeira leva foram Loader e Shims (Degrau 2), WebView (Degrau 4) e Produto (base do paralelo, D2.9, D6.7, D6.9 e D6.11). As faixas de número delas, na regra 4, continuam reservadas.

Regras comuns:

1. **Árvore própria.** Cada frente só escreve na árvore dela. `scripts/preparar-arvore` deixa uma árvore nova pronta para o build completo, com `fontes/` clonado das outras árvores, sem baixar de novo; roda de novo depois de um rebase que mude o `fontes.json`.
2. **Um trabalho pesado por vez (G3).** `limitado`, os `scripts/compilar*`, `scripts/testar` e a verificação completa tomam a trava `trabalho-pesado.trava`, no diretório comum do git, e quem espera mostra quem está com ela. A verificação a solta entre as etapas. O que usa até 2 núcleos roda sem trava, por `leve` nos scripts. À mão: `APK_RUNTIME_TRAVA_PESADA=1 /usr/bin/lockf -k "$(git rev-parse --git-common-dir)/trabalho-pesado.trava" <comando>`.
3. **Integrar a cada meta.** `scripts/integrar evidencias/<degrau>/<arquivo>.log` faz, uma frente por vez, o rebase em `main`, a verificação completa, o commit da evidência e o avanço do `main`. Mudança só em `docs/` e `evidencias/` pede a verificação rápida. Se algo falha, nada muda.
4. **Números reservados.** As frentes de hoje usam os da tabela acima. As da primeira leva, ADRs: Loader 0016 a 0018, Shims 0019 a 0021, WebView 0022 a 0026, Produto 0027 a 0031. Patches, em cada pasta de `patches/`: Loader 0033 a 0039, Shims 0040 a 0044, WebView 0045 a 0054, Produto 0055 a 0064.
5. **Arquivos comuns.** Os documentos de governança e este arquivo são do coordenador. Nos arquivos que todas as frentes tocam (`Cargo.lock`, `compilacao/CMakeLists.txt`, `glue/jni/registro.cpp`, `fontes.json`, `THIRD_PARTY.md`), a mudança é mínima e em bloco próprio.
6. **Cópia de segurança** a cada passo, e no máximo a cada 30 minutos: `git add -A && git update-ref refs/recuperacao/<frente> "$(git stash create)"`.

Os portões, o aceite de ADR, as licenças e os gastos continuam do dono do projeto, e a conferência de cada Degrau, do coordenador.

## Estados

`Não iniciado`, `Em andamento`, `Parado` (Critério de parada atingido), `Concluído`. O estado de um Degrau muda só neste arquivo e no arquivo dele, com a evidência.

## Depois do Degrau 6

Não detalhado ainda. Ordem prevista em [`plano.md`](../plano.md): otimizações que não tiverem entrado antes, Windows, Linux.

Por decisão do dono do projeto em 2026-12-24, o Windows e o Linux começam em paralelo, noutra máquina e com outro agente: [`continuar-no-windows-e-linux.md`](continuar-no-windows-e-linux.md), com a [proposta de Degraus do Windows](windows-proposta.md). Eles usam os ADRs 0051 a 0059 (Windows) e 0060 a 0069 (Linux), e os patches 0100 a 0119 e 0120 a 0139.
