---
status: accepted
---

# As autoridades certificadoras são as do macOS, lidas antes do sandbox e postas onde o Android as procura

O app confia em quem o Mac confia. Quem abre o app lê a confiança do macOS antes de aplicar o sandbox e a escreve na Instalação, no formato do Android, numa pasta que o app só lê. O Conscrypt e a `networkSecurityConfig` a usam sem saber da troca. O conjunto do AOSP não entra, por decisão do dono do projeto ([guardrails](../guardrails.md), G1). Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, na meta D6.1 do [Degrau 6](../roadmap/degrau-6-primeira-entrega.md).

## Como funciona

A leitura é pela interface pública do Security.framework (`SecTrustSettingsCopyCertificates` e `SecTrustSettingsCopyTrustSettings`), em `crates/host/src/certificados.rs`. Vale a ordem do macOS: o ajuste do usuário, depois o do administrador, depois o do sistema.

| No Mac | No app | Onde |
|---|---|---|
| Raiz da Apple ou autoridade instalada pelo administrador, à mão ou por perfil da empresa (MDM), como a da inspeção de TLS | Autoridade do sistema, que todo app aceita | `/apex/com.android.conscrypt/cacerts` |
| Autoridade que só o usuário aceitou | Autoridade do usuário, que vale para o app que a pede na `networkSecurityConfig`, como no Android | `/data/misc/user/0/cacerts-added` |
| Certificado recusado, de autoridade ou de servidor | Recusado em qualquer ponto da cadeia, pela chave | `/data/misc/keychain/pubkey_sha256_blocklist.txt` |
| Aceito, mas de um servidor, e não de uma autoridade | Não entra: no Android, valeria para qualquer nome | |
| Aceito só para um endereço, um app, um uso da chave ou apesar de um erro | Não entra: o Android não tem como dizer isso | |
| Recusado só em parte dos casos | Recusado em todos | |

- **Só autoridade entra:** a que diz isso em `basicConstraints` e pode assinar certificados (`keyUsage`). O "Sempre Confiar" num certificado autoassinado, de um NAS ou de um servidor de desenvolvimento, vale no Mac só para ele. O Android não tem onde guardar isso: tudo o que está nessas pastas assina qualquer nome, e quem tivesse a chave desse servidor passaria por qualquer site. As raízes da Apple entram sempre, porque o macOS as trata como autoridades mesmo quando são antigas e não o dizem.
- **Fora do alcance do app.** A pasta `certificados/` fica na Instalação, fora de `dados/`: o perfil do [ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md) já a deixa só para leitura, e não precisou de regra nova. Sob o perfil, o serviço de confiança do macOS continua inalcançável.
- **A cada abertura** a confiança é lida de novo, o que leva de 0,12 a 0,14 s ([medições](../medicoes/degrau-6.md)), e o disco só muda se ela mudou. O que o usuário recusa hoje vale na próxima vez que o app abrir.
- **Nos testes**, `--certificados PASTA` põe outra pasta no lugar, e a do Mac nem é lida. Nenhum certificado vai para o chaveiro.

## Considered Options

- **Perguntar ao macOS em cada conexão (`SecTrustEvaluateWithError`):** recusada. Traria também as regras da Apple que não estão nos ajustes, mas pediria o serviço de confiança dentro do sandbox e um provedor de TLS nosso no lugar do Conscrypt, e a `networkSecurityConfig` e os pinos do app deixariam de valer como no Android.
- **Guardar a leitura entre aberturas:** recusada. O macOS não avisa por interface pública que as raízes dele mudaram, e uma autoridade retirada continuaria valendo.
- **Ler num processo à parte, enquanto a VM sobe:** adiada. Tiraria esse tempo da abertura, ao preço de mais um processo e de uma espera na primeira conexão. Vale se a abertura a frio passar da meta.
- **Levar as do usuário para as do sistema:** recusada. Daria ao app mais confiança do que o Android dá.

## Consequences

- Uma autoridade instalada no Mac com o app aberto só vale depois de reabrir.
- **Um servidor autoassinado que o Safari aceita, o app recusa**, como um Android recusaria. O caminho é instalar no Mac a autoridade que o assinou. Uma autoridade antiga, da versão 1 do X.509, que não diz o que é, também fica de fora quando não é da Apple.
- **Outro programa do mesmo usuário pode trocar a lista com o app aberto.** O Conscrypt lê a pasta quando precisa de cada autoridade. Ler tudo na abertura não fecharia isso: quem escreve na Instalação também troca o APK e os dados do app. O limite é o do usuário do macOS, e o sandbox protege do app, não dos outros programas.
- As restrições que a Apple aplica por fora dos ajustes, como deixar de aceitar os certificados novos de uma autoridade a partir de uma data, não chegam ao app.
- O certificado recusado é recusado pela chave: outro com a mesma chave também é.
