---
status: accepted
---

# Assinatura do APK conferida pelos esquemas 2 e 3, e atualização por uma troca que vale de uma vez

Instalar, atualizar e voltar conferem a assinatura do APK contra o conteúdo, em Rust, pelos esquemas 2, 3 e 3.1 do Android, sem API do sistema. A Atualização manual monta tudo o que muda numa pasta dentro da Instalação e a faz valer com uma renomeação. Aceito pelo dono do projeto em 2026-12-23.

## A assinatura

- Vale o esquema mais novo presente que serve à API 36: 3.1, 3 e depois 2. O APK do Orca Mobile (`android-v0.0.78`) tem o 2 e o 3, com RSA de 4096 bits e SHA-512.
- Os algoritmos atendidos são os que o `apksigner` grava: RSA PKCS#1 com SHA-256 ou SHA-512 e ECDSA P-256 com SHA-256. Outro é recusado pelo número.
- **Só o esquema 1 (JAR): recusado.** Ele não protege o arquivo inteiro, e o Android 11 em diante não o aceita sozinho em app com alvo na API 30 ou acima.
- Um APK do qual a assinatura do esquema 3 foi retirada é recusado, pela marca que o esquema 2 guarda.
- Quem assinou é o SHA-256 do certificado, guardado em `instalacao.json`. **Troca de chave** com prova de rotação do esquema 3 é recusada como chave diferente, até um app precisar.
- Crates: `rsa`, `p256`, `sha2` e `x509-cert`, do RustCrypto (Apache-2.0 ou MIT). O `ring` foi recusado por trazer C e montagem e chamar o sistema.

## A troca

- Regras do Android: mesmo pacote, mesma chave, versão igual ou maior. Com o app aberto, é recusada pela trava da Instalação.
- `base.apk`, `lib/`, o registro e o `anterior.apk` novos são gravados, até o disco, em `.troca-incompleta/`. Renomear essa pasta para `troca/` é o instante em que a versão nova passa a valer. Levar cada item para o lugar vem depois, pode parar em qualquer ponto, e o próximo comando ou abertura do app conclui.
- `dados/` e `dados-de-aparelho/` não são abertos, movidos nem copiados.
- `voltar` troca o APK em uso pelo `anterior.apk`, conferido de novo, e guarda o que saiu no lugar: voltar outra vez desfaz. É a única forma de pôr uma versão mais antiga.
- Um comando por vez mexe na raiz das Instalações, por uma trava na própria pasta. É ela que garante um uid por app, e quem a toma apaga o que um comando interrompido deixou.

## Considered Options

- **Pasta de troca com uma renomeação que vale (escolhida).**
- **Trocar a pasta inteira da Instalação por outra pronta:** recusada. Moveria os dados do app, e a trava `em-uso` mudaria de arquivo no meio.
- **`renamex_np` com troca atômica de duas pastas:** recusada. É só do macOS.
- **Uma pasta por versão com um ponteiro:** recusada. Muda o formato que a fachada e as outras frentes já usam, sem ganho sobre a escolhida.

## Consequences

- Quem abre uma Instalação sem passar pelo Instalador nem pelo Lançador (o `executar` direto, dos testes) não conclui uma troca interrompida.
- `lib/` entra em toda troca, mesmo vazia: é assim que saem as bibliotecas de um APK para outro que não tem nenhuma.
