# Montar e publicar uma versão

Este guia é de quem mantém o projeto. Ele responde o que uma versão do APK Runtime tem, como ela é montada e conferida, e como se publica sem deixar ninguém com metade dela.

Estado: `scripts/montar-versao` monta e confere tudo no Mac e não envia nada. A chave que assina as versões existe desde 2026-12-30. Nenhuma versão foi publicada.

**Montar e publicar são duas coisas.** Montar pode ser feito quantas vezes for preciso. Publicar só o dono do projeto autoriza, uma versão de cada vez.

## O que uma versão tem

| Arquivo | Para quem |
|---|---|
| `instalar.sh` | Quem instala pela primeira vez, [pela linha no Terminal](instalar-e-abrir.md#instalar-por-uma-linha-no-terminal). Ele baixa só o DMG desta versão, e tem o SHA-256 dele escrito dentro |
| `APK-Runtime-<versão>.dmg` | O `instalar.sh` |
| `APK-Runtime-<versão>-macos-aarch64-*.parte` | Quem já tem o APK Runtime e o atualiza |
| `APK-Runtime-<versão>-macos-aarch64.lista` | O mesmo. É a lista assinada das partes, e é ela que anuncia a versão |
| `apk-runtime-fontes-*.tar.xz`, `cef-*.tar.xz`, `chromium-*.tar.xz` | Quem quer o fonte. As licenças pedem que ele esteja na mesma página do binário ([licenças](licencas.md)) |
| `AVISOS.txt` | As licenças e os avisos de tudo o que o Runtime leva |
| `INDICE.txt` | O nome, o tamanho e o SHA-256 de cada um dos outros |

## A chave, uma vez só

Quem assina as versões é uma chave do projeto, [uma só, sem cópia](../adr/0045-uma-chave-sem-copia-assina-as-versoes.md). **Ela já existe:** foi criada em 2026-12-30, no chaveiro da conta do Mac em que as versões são montadas, e não se cria outra. A parte pública, uma linha de 66 letras e números, está em [`compilacao/pacote/chaves-das-versoes`](../../compilacao/pacote/chaves-das-versoes) e vai em todo pacote.

Para ver se o chaveiro ainda tem a mesma, sem mudar nada:

```sh
saida/cargo/target/release/publicar chave
```

**O macOS só entrega a chave sem perguntar ao programa que a criou,** e o reconhece pelo conteúdo. O `publicar` que o `./verificar` deixa é igual enquanto o código não muda. Um feito à mão, com `cargo build`, já é outro. Quando o código muda, o macOS pede a senha do chaveiro na hora de assinar, e alguém tem de estar no Mac para responder. Esse pedido ainda não foi visto na tela.

## Montar

1. Mude o número em [`compilacao/pacote/versao`](../../compilacao/pacote/versao) e leve a mudança a `main`, por um pull request.
2. Nesse commit, com a árvore limpa, rode `./verificar`. Ele compila e testa o pacote que vai ser publicado.
3. Uma vez por Mac, baixe o fonte do Chromium e do CEF, cerca de 1 GB, com `python3 scripts/juntar_fontes.py --baixar-cef`.
4. Monte:

```sh
scripts/montar-versao --anterior caminho/da/ultima.lista
```

A lista é a da última versão publicada: é por ela que o comando sabe que o número novo é maior. Na primeira versão de todas, no lugar dela vai `--primeira`.

O macOS pode pedir a senha do chaveiro, onde fica a chave que assina. Tudo aparece junto em `saida/versoes/<versão>/`, depois de conferido. Se algo falha, a pasta não aparece.

**O que o comando recusa** ([`montar-versao`](../../scripts/montar-versao), [`conferir_versao.py`](../../scripts/conferir_versao.py)):

- Árvore com mudança sem commit, pacote de outro commit ou mexido depois de feito.
- Número que não passa do da última versão, ou chave que o próprio pacote não aceitaria.
- Peça com a licença ainda em aberto.
- Arquivo que falta, que sobra ou que é de outra versão. O Runtime do DMG, o das partes e o do pacote são comparados arquivo por arquivo, com a marca de executável.
- `instalar.sh` que não é, letra por letra, o molde preenchido para aquele DMG.
- DMG com algo a mais ou a menos, também um link ou uma pasta vazia, com um app cuja assinatura não confere, ou com um programa, um ícone ou um fundo que não são os que o `gerar-dmg` fez.
- Lista que não foi assinada por uma das chaves do pacote.
- Dado pessoal de quem montou: o nome e a pasta da conta, o número dela, o nome do computador, com e sem o domínio da rede, e o nome e o e-mail do git, os do clone e os da conta. No DMG, ele é procurado no disco cru, também entre o que foi apagado. Nas partes e nos fontes, no que está comprimido, e dentro dos `.jar`, `.apk` e `.zip`.

**Se ele recusa uma versão certa pelo nome da conta.** Um nome que é uma palavra comum, como `maria`, `daniel` ou `admin`, está no próprio pacote, e o comando não sabe distinguir. Monte noutra conta do Mac, com um nome que não esteja em lugar nenhum. A chave que assina fica no chaveiro da conta: escolha a conta antes de criar a chave. O mesmo vale para o nome do Mac, que se muda em Ajustes do Sistema.

**O que ele não vê.** Se falta um desses dados, se um `.zip` não abre, ou se há um `.gz`, `.xz` ou `.bz2`, o comando diz no fim o que não procurou. Os `.pak` do Chromium não são abertos: um sexto dos recursos do maior deles está em Brotli, que o Python do macOS não lê. Eles vêm prontos do CEF, e o nosso build só os copia.

## Publicar

**Só com a autorização do dono do projeto para aquela versão.** Os passos rodam na raiz do projeto e usam o [`scripts/gh-do-projeto`](../../scripts/gh-do-projeto). Ele chama o `gh`, a ferramenta do GitHub, sempre com a conta e o repositório do projeto. O `gh` puro usa a conta que estiver ativa no Mac, e a versão sairia no nome dela. O número do exemplo é o da primeira.

1. **Confira as notas e crie um rascunho.** Escreva as notas em `saida/notas.md`. Elas são públicas, e o primeiro comando recusa um dado pessoal nelas. Só quem mantém o repositório o vê, e a tag só nasce quando ele é publicado. O commit é o que o `INDICE.txt` diz na primeira linha.
2. **Envie os arquivos, e a lista por último, num comando só dela.** Dentro de um comando, o `gh` envia vários ao mesmo tempo, sem ordem certa. Se um envio parar no meio, repita o comando com `--clobber` no fim: ele troca o que já tinha chegado.
3. **Prove o rascunho num Mac limpo.** O [`mac-limpo.yml`](../../.github/workflows/mac-limpo.yml) instala dele em duas máquinas do GitHub que nunca tiveram o projeto, uma com o macOS 15 e outra com o 26, e vai da linha do Terminal até um app aberto. As duas têm de passar. O resumo de cada uma diz também o que ela não prova.
4. **Confira o que está no rascunho,** só agora, porque a prova roda com um token que poderia mudá-lo. Baixe tudo para outra pasta, que ainda não existe, e compare com o `INDICE.txt` da que foi montada. Todas as linhas têm de dizer `OK`. A pasta também fica em `saida/`: um arquivo novo fora dela é uma mudança na árvore, e o `montar-versao` passaria a recusar.
5. **Publique,** como a mais recente e nunca como prévia. Daqui em diante, nenhum arquivo muda.
6. **Prove a publicada,** antes de anunciar: o mesmo, agora com a linha que a pessoa copia, indo ao GitHub.
7. **Na primeira versão,** ponha no README [o texto que já está pronto](#o-texto-do-readme-para-o-dia).

```sh
pasta=saida/versoes/0.1.0
# 1
python3 scripts/conferir_envio.py --texto saida/notas.md && scripts/gh-do-projeto release create v0.1.0 --draft --target COMMIT --title "APK Runtime 0.1.0" --notes-file saida/notas.md
# 2
scripts/gh-do-projeto release upload v0.1.0 "$pasta"/INDICE.txt "$pasta"/AVISOS.txt "$pasta"/instalar.sh "$pasta"/*.dmg "$pasta"/*.parte "$pasta"/*.tar.xz
scripts/gh-do-projeto release upload v0.1.0 "$pasta"/*.lista
# 3
scripts/gh-do-projeto workflow run mac-limpo.yml -f versao=0.1.0 -f modo=rascunho
scripts/gh-do-projeto run list --workflow mac-limpo.yml
```

A prova leva alguns minutos, e o segundo comando diz quando acabou. Só então:

```sh
# 4
scripts/gh-do-projeto release download v0.1.0 --dir saida/conferencia
awk 'NR > 2 { print $3 "  " $1 }' "$pasta/INDICE.txt" | (cd saida/conferencia && shasum -a 256 --check)
```

**Só passe ao 5 se as duas máquinas passaram e todas as linhas dizem `OK`.** Se uma disser `FAILED`, não publique: envie aquele arquivo de novo, com `--clobber`, e repita o 3 e o 4, este noutra pasta. O passo 5 está separado porque, colado junto, ele publicaria também com um arquivo estragado.

```sh
# 5
scripts/gh-do-projeto release edit v0.1.0 --draft=false --prerelease=false --latest
```

Depois de publicada:

```sh
# 6
scripts/gh-do-projeto workflow run mac-limpo.yml -f versao=0.1.0 -f modo=publicada
```

**Por que um rascunho.** Publicada, a versão passa a ser a que `releases/latest/download/instalar.sh` entrega. Se os arquivos fossem enviados depois, a linha falharia enquanto o DMG não chegasse. No rascunho, tudo aparece de uma vez.

**Por que a lista por último, mesmo assim.** Quem já tem o APK Runtime procura uma versão pela lista dela. Se um envio parar no meio e alguém publicar o rascunho por engano, sem a lista a versão não é anunciada.

**O número não volta atrás.** Cada computador guarda o maior número que já instalou e não baixa nada abaixo dele. Se uma versão sai com um número alto demais, como 0.30.0 no lugar de 0.3.0, apagá-la do GitHub não desfaz isso em quem já a instalou: as seguintes têm de passar dela. Confira o número antes de enviar a lista, que é o que anuncia a versão.

**Por que nunca como prévia.** Para o GitHub, a mais recente é a última que não é prévia nem rascunho, pela data do commit ([documentação](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)). Marcada como prévia, a linha continuaria a instalar a versão de antes. A procura do Runtime também ignora as prévias ([`runtime.rs`](../../crates/instalador/src/origem/runtime.rs)).

**As versões imutáveis estão ligadas** neste repositório ([documentação](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases)). O rascunho ainda muda. Publicada a versão, os arquivos e a tag dela travam para sempre.

- **Um arquivo esquecido ou errado pede uma versão nova,** com outro número. Nem apagar a versão libera o número: a tag não pode ser usada de novo.
- **O que ainda muda:** o título, as notas, e se ela é uma prévia ou a mais recente.
- **O que elas não dão:** quem tomasse a conta ainda publicaria outra versão, ou mudaria qual é a mais recente. A linha segue a mais recente, e por isso elas não a protegem.

**Se uma versão sair com defeito,** a linha continua a instalá-la enquanto ela for a mais recente. São dois passos:

1. **Pare a entrega.** Marque a ruim como prévia, e a anterior como a mais recente. A linha volta a instalar a anterior, e a procura do Runtime deixa de oferecer a ruim.
2. **Publique outra, com o número maior.** Quem já instalou a ruim só sai dela assim: o Runtime não aceita um número menor, nem com a linha rodada de novo.

```sh
scripts/gh-do-projeto release edit v0.2.0 --prerelease
scripts/gh-do-projeto release edit v0.1.0 --latest
```

Na primeira versão não há anterior. Marcada como prévia, a linha falha com um erro do `curl` e não instala nada, até sair a seguinte.

## O texto do README para o dia

O README diz hoje que não há versão para baixar. No dia da primeira, este texto entra antes de "Experimente", e o aviso "Não há binário" sai. O README em inglês recebe o do [guia em inglês](../en/guides/publicar-uma-versao.md#the-readme-text-for-the-day). Até lá, a linha dele não funciona.

```markdown
## Instale

Num Mac com Apple Silicon e macOS 14.4 ou mais novo, cole no Terminal:

    curl --proto '=https' -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh | bash

O script baixa o APK Runtime desta página, confere, põe na pasta Aplicativos e abre a janela. Não
pede senha e não usa sudo. São 174 MB de download e 511 MB em disco. O guia conta como ler o script
antes e como remover tudo depois: docs/guias/instalar-e-abrir.md.

O APK Runtime não é notarizado pela Apple: o projeto não paga a conta de desenvolvedor dela. Por isso
o caminho é o Terminal, e não um DMG baixado pelo navegador, que o macOS recusaria abrir.
```

## Sem resposta ainda

- Nenhuma versão passou por estes passos. Os comandos do `gh` saem da ajuda dele e da documentação do GitHub, e nunca foram usados aqui.
- O `mac-limpo.yml` ainda não rodou no GitHub: ele precisa de um rascunho. O roteiro dele passa neste Mac, em pastas temporárias ([`mac_limpo.py`](../../scripts/mac_limpo.py)).
- Um Mac de uma pessoa, com o Terminal aberto e as proteções de fábrica, ainda não foi testado.

## Onde ler mais

- [Instalar e abrir](instalar-e-abrir.md): o que acontece com quem recebe a versão.
- [`crates/publicar`](../../crates/publicar/src/main.rs): o programa que assina.
- [`juntar_fontes.py`](../../scripts/juntar_fontes.py): os fontes que vão junto.
- [`teste_montar_versao.py`](../../scripts/teste_montar_versao.py): uma versão montada com uma chave de teste e instalada, até um app aberto.
