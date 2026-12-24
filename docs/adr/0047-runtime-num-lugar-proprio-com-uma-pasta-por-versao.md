---
status: accepted
---

# O Runtime é instalado num lugar próprio, uma pasta por versão, e um link diz qual vale

O Runtime que os apps usam deixa de ser a pasta do build. `apk-runtime runtime instalar` o copia para `~/Library/Application Support/APK Runtime/Runtime/<versão>` e o põe em vigor de uma vez, para todos os apps. Quem está aberto segue com a versão em que abriu, e a anterior fica guardada para `runtime voltar`. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, na [primeira entrega](../roadmap/degrau-6-primeira-entrega.md).

## Por quê

Até aqui, o Lançador abria o Runtime de `saida/pacote`. Um build novo, ou a pasta do projeto apagada, derrubava os apps instalados.

## Como funciona

- **A versão** é o commit de que o pacote saiu e um resumo do conteúdo dele: `999bb95abcde-0123456789ab`, com `-modificado` no meio se havia mudança sem commit. O empacotamento grava o commit no arquivo `commit` do pacote. O resumo separa dois builds do mesmo commit e mostra se uma pasta instalada foi mexida: instalar de novo a mesma versão a refaz.
- **O link `atual`** aponta para a versão em vigor, e é por ele que os Lançadores acham o Runtime. A versão nova é copiada ao lado, até o disco, conferida e posta no lugar com o nome dela. Renomear um link novo por cima do velho é o instante em que ela passa a valer. O que falta depois, dizer qual é a anterior, fica anotado antes, e o próximo comando conclui.
- **Os Lançadores não mudam.** O caminho deles é sempre o mesmo. O que ainda aponta para outra pasta, como a do build, passa para o link na primeira vez. O caminho está nos recursos, fora da assinatura: a identidade não muda, e a chave no Keychain continua legível.
- **O app aberto** troca o link pelo caminho real ao abrir e segura uma trava na pasta da versão até terminar. Só se apaga uma versão que não é a em vigor nem a anterior e que ninguém segura. A que não sai agora sai no próximo `runtime instalar`.
- **Voltar** põe em vigor a versão anterior. Voltar outra vez desfaz.
- **O primeiro uso.** `instalar`, `atualizar` e `voltar` um app usam o Runtime em vigor. Se não há nenhum, instalam o da pasta do comando. Se o da pasta é outro, avisam e não trocam: trocar é sempre pedido.
- **Os testes** dizem as pastas deles (`--raiz`, `--lancadores`, `--runtimes`). Com `--raiz` e sem `--runtimes`, os apps usam o Runtime da pasta do comando, como antes.

## O programa do Lançador, quando muda

O [ADR 0027](0027-lancador-fino-por-app-com-o-processo-no-runtime.md) diz que um Runtime com outro programa do Lançador muda a identidade dos Lançadores refeitos, e que a chave mestra teria de ser regravada antes. Aqui isso deixa de acontecer sozinho: um Lançador de app que já tem chaves no cofre mantém o executável e a assinatura que tem, mesmo ao ser refeito. A interface que ele chama é estável, e ele abre um Runtime novo.

Sobra um caso. Se o usuário apaga o Lançador e o refaz com um Runtime cujo programa é outro, a identidade é nova, e o macOS não entrega a chave. O app abre e avisa que as credenciais não abriram.

## Quando o Runtime some

- **Ao abrir,** o Lançador diz que o Runtime não está lá ou o que falta nele, no log e, aberto pelo Finder ou pelo Dock, num aviso. A conferência é por um arquivo de cada parte, sem ler o conteúdo.
- **Com o app aberto,** ele não pode continuar: a próxima classe ou biblioteca não é achada. Um processo do Runtime, o `acompanhante`, vigia as pastas da versão, pede ao app que feche e diz ao usuário por que ele fechou, e que os dados continuam guardados.
- **Por que outro processo.** O aviso na janela do próprio app foi tentado: ele quebra poucos milissegundos depois de a pasta sumir, antes de a janela do aviso aparecer. O `acompanhante` é o mesmo processo que abre os endereços da web ([ADR 0031](0031-endereco-da-web-aberto-fora-do-sandbox.md)), com um trabalho a mais. Não há um processo novo por app.
- **O app pode perder o que não gravou.** O pedido de fechar é o do ciclo de vida normal, mas o app pode quebrar antes de atendê-lo.

## O que foi medido

Neste MacBook, em 2026-12-23: instalar um Runtime de 482 MB levou 1,7 s. No APFS a cópia é um clone, que só ocupa espaço no que mudar depois.

## Considered Options

- **Uma pasta por versão e um link (escolhida).**
- **O caminho da versão em cada Lançador:** recusada. A troca seria uma gravação por app, e uma parada no meio deixaria uns com a versão nova e outros com a velha.
- **Uma pasta só, trocada por renomeação:** recusada. O app aberto acha as classes e as bibliotecas pelo caminho, e passaria a misturar duas versões.
- **Uma pasta de troca, como a do APK ([ADR 0028](0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md)):** recusada aqui pelo mesmo motivo. O APK só troca com o app fechado. O Runtime é de todos os apps, e exigir todos fechados impediria a atualização.
- **Guardar todas as versões:** recusada. São centenas de megabytes cada uma, e a volta só pede a anterior.

## Consequences

- Depois de um build, os apps instalados continuam com o Runtime instalado. Para conferir o build novo neles, é preciso `runtime instalar`.
- O pacote ganha o arquivo `commit`, e sem ele o Runtime não é instalado.
- O Runtime instalado fica na pasta do usuário, com a permissão dele. O limite do ADR 0027 não muda: quem já roda programas como o usuário, fora do sandbox, pode trocá-lo.
- O nome da versão não diz qual é mais nova: não há comparação, e instalar um Runtime mais antigo é permitido.
- Com a trava presa por um app aberto por muito tempo, uma versão velha ocupa espaço até o `runtime instalar` seguinte ao fechamento.

## Nota de 2026-12-24, depois do aceite

- **`runtime instalar` faz o macOS conferir o código antes de pôr a versão em vigor.** O macOS examina cada arquivo com código na primeira vez que ele é carregado, e quem esperava era o usuário, na primeira abertura. Agora um programa do pacote, o `preparar-codigo`, registra a assinatura de cada arquivo e o mapeia como código, sem executar nada dele, com a versão ainda na pasta temporária. O resultado do macOS vale pelo arquivo, e a troca de nome da pasta não o perde.
- **O preço:** a instalação passa a levar de 7 a 18 s, com uma linha que diz o que está acontecendo. A primeira abertura cai de 17,5 s para 1,1 s ([medidas](../medicoes/degrau-6.md#2026-12-24-a-primeira-abertura-depois-de-instalar-um-runtime)).
- **Se o preparo falha,** o Runtime é instalado do mesmo jeito, e o comando avisa que a primeira abertura vai demorar.
