---
status: accepted
---

# O fuso horário, o idioma e o formato de hora do app são os do sistema hospedeiro

O app aberto no Mac estava sempre em inglês dos Estados Unidos, com 12 horas, e mostrava as horas do Java em GMT, porque nada disso chegava ao Runtime. As bibliotecas nativas dele, como o motor de JavaScript, usavam a libc do macOS e já viam o fuso do Mac: o mesmo app tinha duas horas. Agora os três vêm da camada de hospedeiro, na abertura e a cada mudança. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, na meta D5.4 do [Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md).

## Fuso horário

- **A camada de hospedeiro guarda o fuso do processo** (`crates/host/src/fuso.rs`), como guarda a rede ([ADR 0042](0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)). O do Mac vem da CoreFoundation, e o aviso de mudança é o que a libc do macOS usa.
- **No Java**, o nome dele fica em `persist.sys.timezone`, e o `TimeZone` o lê de lá, como o `RuntimeInit` do Android arma.
- **Na libc das bibliotecas do app** (`localtime_r`, `strftime`), a conta usa o mesmo fuso.
- **Quando ele muda com o app aberto**, o processo relê o fuso e o app recebe `ACTION_TIMEZONE_CHANGED`. Nenhuma Activity é recriada, porque o fuso não faz parte da configuração.
- **O horário de verão não é uma mudança de fuso:** as regras dele estão no próprio fuso, e o Android também não avisa.

## Idioma e formato de hora

- **O app recebe a lista de idiomas preferidos do Mac**, na ordem e com a região de cada um; o que não diz a região ganha a do Mac. O separador decimal e o primeiro dia da semana saem do idioma. Se a pessoa escolheu outro primeiro dia, ele vai junto, como o Android o guarda (`pt-BR-u-fw-mon`).
- **O formato de hora só vai quando a pessoa escolheu um diferente do costume do idioma**, em `Settings.System.TIME_12_24`. Sem escolha, ela fica nula, e o Android decide pelo idioma.
- **A mudança de idioma segue o caminho de qualquer configuração:** a Activity que não a declara em `android:configChanges` é recriada com o estado salvo, e o app recebe `ACTION_LOCALE_CHANGED`. A do formato de hora não recria nada: quem observa a configuração é avisado, e o app recebe `ACTION_TIME_CHANGED`.
- **Quem lê as preferências do Mac é outro processo.** O sandbox do app ([ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md)) não as alcança. O `preferencias-do-mac`, do pacote, começa antes de o app se fechar no perfil, lê o arquivo das preferências globais a cada troca e manda por um cano só os idiomas e o formato. Não recebe nada do app e termina junto com ele. Ocupa 1,4 MB e só roda quando o arquivo muda.

## Nos testes

O fuso é GMT, o idioma é inglês dos Estados Unidos e ninguém escolheu formato de hora, seja o que for no Mac. O teste põe outros no lugar, só no processo dele. Só a janela do usuário tem os do Mac, e ela recusa os sintéticos.

## Considered Options

- **Definir `TZ` no processo:** recusada. O log do Runtime usa a libc do macOS, e nos testes sairia em outro fuso que o do Mac, com que as medições o comparam. O app também veria a variável, que no Android não existe.
- **Deixar o app ler as preferências globais do Mac, com uma regra no sandbox:** recusada. O perfil só separa por domínio, e o global também tem dados pessoais, como as substituições de texto que a pessoa cadastrou.
- **Ler tudo só na abertura:** recusada. Quem viaja ou troca o idioma com o app aberto continuaria com o de antes.

## Consequences

- As regras de fuso do Java vêm da base do Android, e as da libc, da do macOS. Um país que muda de regra pode aparecer antes numa do que na outra.
- A sigla do fuso (`%Z`) é a do inglês dos Estados Unidos: `EST`, `GMT-3`. A do Android para São Paulo é `-03`.
- O separador de números que a pessoa escolheu à parte, em Ajustes do Sistema, não vai: o Android não tem onde guardá-lo.
- O `Intl` do Hermes usa o fuso, o idioma e os separadores do app, mas não a escolha de 12 ou 24 horas: ele segue o costume do idioma.
- A página de um WebView usa o fuso do macOS, direto do motor: no app aberto pelo usuário é o mesmo; num teste, não. Os idiomas dela são os da abertura do motor, e não mudam com o app aberto.
