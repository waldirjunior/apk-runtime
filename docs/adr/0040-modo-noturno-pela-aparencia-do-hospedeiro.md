---
status: accepted
---

# O modo noturno do app é a aparência do sistema hospedeiro, e entra pela tela

Com o macOS na aparência escura, a barra da janela saía escura e o app, no tema do sistema, saía claro: a configuração que o Runtime dava ao app não dizia nada sobre o modo noturno. Agora ele vem da aparência do hospedeiro, na abertura e a cada mudança. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, na meta D5.7 do [Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md).

## Como funciona

- **A aparência é parte da tela** que a camada de hospedeiro descreve ([ADR 0014](0014-camada-de-hospedeiro-da-janela.md)), junto do tamanho e da densidade. A janela avisa a mudança pelo mesmo evento, e o `Configuration.uiMode` sai dela.
- **O caminho no app é o de qualquer mudança de configuração:** a Activity que não declara `uiMode` em `android:configChanges` é recriada com o estado salvo; a que declara, como a do Orca Mobile, só recebe o aviso, e refazer o tema é com ela, como no Android.
- **O serviço `uimode`** responde `getNightMode` com a mesma configuração. Um app mudar o modo noturno do sistema (`setNightMode`) falha com o nome.
- **A página de um WebView** lê em `prefers-color-scheme` o tema do app (`isLightTheme`), como no Android, e não a aparência do Mac: um app só claro continua com páginas claras.
- **Nos testes, a aparência é a clara**, seja qual for a do Mac, e só o processo do teste muda a dele. A janela do usuário recusa a sintética.

## Considered Options

- **Um evento próprio para a aparência:** recusado. Repetiria o caminho do tamanho até a mesma transação de configuração, e uma tela com os dois mudados viraria duas recriações.
- **Deixar a página seguir o macOS, que é o padrão do motor:** recusada. O app que o usuário pôs em claro teria páginas escuras.

## Consequences

- **No Orca Mobile, a preferência da página só muda ao abrir o app.** Ele recebe o aviso e troca as próprias cores, mas o AppCompat dele não refaz o tema da Activity, de onde o WebView tira a preferência. O código é o do app e o do framework, sem mudança; num Android não foi conferido.
- A barra da janela é do macOS e segue o Mac. Quando o usuário escolhe no app um tema diferente do sistema, ela não acompanha.
