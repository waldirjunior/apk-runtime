---
status: accepted
---

# Framework Android real dentro do processo do app

O Runtime executa cada APK em um processo nativo do sistema hospedeiro, com o ART e o `framework.jar` reais do AOSP carregados nele, e substitui o `system_server` por serviços de sistema falsos no mesmo processo. Decidido em 2026-12-17 porque o objetivo é desempenho, liberdade de evoluir e empacotamento como produto, com o app rodando sem o Android inteiro.

## Considered Options

- **Máquina virtual com imagem AOSP**: rejeitada. Tem custo fixo de memória e de inicialização, e o app deixa de ser um processo do hospedeiro.
- **Reimplementar o framework**, como fazem ATL e WineDroid: rejeitada. A compatibilidade com apps modernos fica limitada ao que foi reescrito.

## Consequences

O ART precisa ser portado para cada sistema hospedeiro, a começar pelo macOS, onde o AOSP o desativou em 2020. Os serviços falsos precisam ser revistos a cada versão do Android adotada.
