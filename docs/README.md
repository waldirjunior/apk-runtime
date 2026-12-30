# Documentação do projeto

*In English: this page is for people working on the project. It covers its status, its rules and where each document is. It is in Portuguese, like the documents it lists. The [guides](en/guides/README.md) exist in English.*

O que é o APK Runtime, o que ele roda e como experimentar está no [`README.md`](../README.md) da raiz, com a [versão em português](../README.pt-BR.md). Aqui fica o que serve a quem trabalha no projeto: estado, regras e onde está cada coisa.

## Estado

Em 2026-12-29. O estado de cada Degrau vale o que está no [roadmap](roadmap/README.md), que é onde ele muda.

| Data | Marco |
|---|---|
| 2026-12-18 | Plano confirmado, com desenvolvimento local, e preparação concluída: verificação local (`./verificar`), gancho de commit, fontes do Android 16 e origem do framework decidida no portão P1 |
| 2026-12-19 | [Degrau 0](roadmap/degrau-0-art-macos.md) concluído: o ART roda no macOS arm64. [Degrau B](roadmap/degrau-b-framework-sem-janela.md) concluído: o framework sobe e a Activity chega ao `onResume` |
| 2026-12-22 | [Degrau 1](roadmap/degrau-1-app-kotlin-em-janela.md) concluído: o app Kotlin em janela nativa. As frentes passam a andar em paralelo |
| 2026-12-23 | [Degrau 2](roadmap/degrau-2-biblioteca-nativa.md) concluído: as bibliotecas nativas do APK. Sandbox próprio, Lançador, atualização e cofre de chaves aceitos |
| 2026-12-24 | [React Native](roadmap/degrau-3-react-native.md), [WebView](roadmap/degrau-4-webview.md), [tela inicial do Orca Mobile](roadmap/degrau-5-orca-tela-inicial.md) e [Primeira entrega](roadmap/degrau-6-primeira-entrega.md) em andamento. Decidido seguir com o interpretador rápido do ART ([portão P4](roadmap/degrau-3-react-native.md#portão-p4)). A assinatura com Developer ID fica adiada. O projeto passa a ser aberto, sob a MPL-2.0 ([ADR 0048](adr/0048-projeto-aberto-sob-a-mpl.md)) |
| 2026-12-29 | A conta de desenvolvedor da Apple não será aberta, pelo custo. O download público para Mac será sem ela, por uma linha colada no Terminal ([nota do ADR 0049](adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md#nota-de-2026-12-29-sobre-a-conta-da-apple-e-o-download)); o script está sendo feito, e nada foi publicado. Uma chave só, sem cópia, assina as versões ([ADR 0045](adr/0045-uma-chave-sem-copia-assina-as-versoes.md)) |

## Onde está cada coisa

| Arquivo | Conteúdo |
|---|---|
| [`GLOSSARY.md`](../GLOSSARY.md) | Vocabulário do projeto. Vale para documentos, código e conversas |
| [`guias/`](guias/README.md), [`en/guides/`](en/guides/README.md) | O que se aprendeu, um guia por assunto, em português e em inglês |
| [`AGENTS.md`](../AGENTS.md) | O que um agente precisa saber antes de mexer aqui, em inglês. Quem vai trabalhar num PC segue para [`continuar-no-windows-e-linux.md`](roadmap/continuar-no-windows-e-linux.md) |
| [`plano.md`](plano.md) | O plano confirmado: objetivo, premissas, Escada, orçamento de desempenho, riscos |
| [`arquitetura.md`](arquitetura.md) | Peças do Runtime, fronteiras entre elas, camada de hospedeiro, layout do repositório |
| [`roadmap/`](roadmap/README.md) | Um arquivo por Degrau, com metas, testes unitários, validação e definição de concluído |
| [`guardrails.md`](guardrails.md) | Regras que nenhum trabalho pode quebrar e como cada uma é verificada |
| [`qualidade.md`](qualidade.md) | Níveis de teste, definição de concluído comum a todos os Degraus, validação e medições |
| [`adr/`](adr/) | Decisões de arquitetura difíceis de reverter |
| [`medicoes/`](medicoes/) | Os números de cada Degrau, com a máquina, o commit e como repetir |
| [`pesquisa/`](pesquisa/README.md) | Relatórios de pesquisa que sustentam o plano |

## Regras de manutenção

- Documentação, código, testes e evidências ficam juntos.
- O que é baixado ou gerado por build fica em `fontes/` e `saida/`, fora do versionamento.
- Decisão nova que seja difícil de reverter, surpreendente e fruto de escolha real ganha um ADR. Termo novo entra no glossário no momento em que é resolvido.
- Um Degrau só muda de estado no roadmap com a evidência registrada no arquivo dele.
- Os números do `README.md` da raiz ficam numa tabela só. Quando uma medição nova os muda, a tabela muda nos dois idiomas, com o link para a medição.
