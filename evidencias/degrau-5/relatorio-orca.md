# Relatório da frente Orca Mobile (Degrau 5)

2026-12-23. O Orca Mobile oficial `android-v0.0.78`, sem mudança nele e sem código específico para ele no Runtime, abre no macOS, chega à tela inicial e deixa navegar em tudo o que não depende de pareamento.

## Metas

O estado de cada uma, com a evidência, está em [`degrau-5-orca-tela-inicial.md`](../../docs/roadmap/degrau-5-orca-tela-inicial.md#estado-das-metas), e a tabela da D5.4, na [seção dela](../../docs/roadmap/degrau-5-orca-tela-inicial.md#d54-o-que-o-app-pediu).

| Metas | Estado | Commits principais |
|---|---|---|
| D5.1 a D5.4, D5.6, D5.7 e D5.9 | Prontas | `5426524`, `009d756`, `17143cb`, `26055e5` |
| D5.5 | Pronta; o cofre é da frente Produto, e o módulo do app foi provado no pareamento | `52305b7`, `7b5195f` |
| D5.8 | Pronta, sem comparação com um Android de verdade | `5426524` |
| D5.10 | Medida, menos a abertura a frio | `81a5e7e`, `a74a22a` |
| Fora das metas: modo escuro, fuso, idioma e 24 horas | Prontos | `ba798a6`, `4e4966a`, `3892dd3` |

## Decisões

- [ADR 0037](../../docs/adr/0037-sqlite-do-aosp-no-libandroid-runtime.md): o SQLite do AOSP no `libandroid_runtime`.
- [ADR 0038](../../docs/adr/0038-permissoes-decididas-pelo-manifesto-sem-perguntar.md): a permissão é decidida pelo manifesto, sem perguntar.
- [ADR 0040](../../docs/adr/0040-modo-noturno-pela-aparencia-do-hospedeiro.md): o modo noturno é a aparência do Mac.
- [ADR 0041](../../docs/adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md): fuso, idioma e formato de hora são os do Mac. O idioma é lido por um processo auxiliar, porque o sandbox não separa essa preferência de dados pessoais.

As quatro esperam o aceite do dono do projeto. A 0039 foi substituída pela [0042](../../docs/adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md), da frente Rede.

## Medições

Em [`docs/medicoes/degrau-5.md`](../../docs/medicoes/degrau-5.md): 185 MB, nenhum processo residual, CPU parado de 3,02% e fluidez de 50,8 e 56,8 quadros por segundo. CPU parado e fluidez não batem a meta.

## Regras quebradas

- **Rede nos testes.** Até as 10:40, execuções do app podem ter consultado `api.github.com`, a checagem pública de versão dele, sem credencial nem dado do usuário. A regra era nenhum teste falar com a internet. Hoje só a janela do usuário tem rede.
- **Gancho.** Durante uma montagem de pilha que foi descartada, um commit de conflito só de documentação passou sem o gancho. Nada dele entrou em main.

## Não verificado

- A abertura a frio, que pede reiniciar o Mac.
- A tela contra um Android de verdade.
- A troca de aparência, idioma, fuso e formato de hora nos Ajustes do próprio Mac com o app aberto. Os testes usam valores sintéticos. A de aparência e a de idioma estão na conferência manual.
- As medições numa tela Retina e com a máquina livre de verdade.

## Para o Degrau 6

Em [O que o Degrau 6 precisa saber](../../docs/roadmap/degrau-5-orca-tela-inicial.md#o-que-o-degrau-6-precisa-saber). Além disso:

- **O teste do pareamento é sensível a outro app aberto.** Sob o limite de CPU do projeto e com o Orca Mobile de outra frente aberto, a fluidez dele ficou em 16 e 17 quadros por segundo. Em prioridade normal, com os mesmos binários, foi de 61.
- **A página de um WebView** fica com o idioma da abertura do motor, e não muda com o app aberto.
