# Montar e publicar uma versão

Este guia é de quem mantém o projeto. Ele responde o que uma versão do APK Runtime tem, como ela é montada e conferida, e como se publica sem deixar ninguém com metade dela.

Estado: `scripts/montar-versao` monta e confere tudo no Mac e não envia nada. Nenhuma versão foi publicada, e a chave que assina as versões ainda não existe: ela é criada [na hora da primeira](../adr/0045-uma-chave-sem-copia-assina-as-versoes.md).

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

## Montar

1. Mude o número em [`compilacao/pacote/versao`](../../compilacao/pacote/versao) e leve a mudança a `main`, por um pull request.
2. Nesse commit, com a árvore limpa, rode `./verificar`. Ele compila e testa o pacote que vai ser publicado.
3. Uma vez por Mac, baixe o fonte do Chromium e do CEF, cerca de 1 GB, com `scripts/juntar_fontes.py --baixar-cef`.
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
- Arquivo que falta, que sobra ou que é de outra versão. O Runtime do DMG, o das partes e o do pacote são comparados arquivo por arquivo.
- Dado pessoal de quem montou: o nome e a pasta da conta, o nome do computador, o e-mail e o número da conta. No DMG, ele é procurado no disco cru, também entre o que foi apagado. Nos fontes, dentro do arquivo comprimido.

## Publicar

**Só com a autorização do dono do projeto para aquela versão.** Os passos usam o `gh`, a ferramenta do GitHub, na pasta da versão montada. O número do exemplo é o da primeira.

1. **Crie um rascunho.** Só quem mantém o repositório o vê, e a tag só nasce quando ele é publicado. O commit é o que o `INDICE.txt` diz na primeira linha.
2. **Envie os arquivos, e a lista por último,** na ordem do `INDICE.txt`.
3. **Confira o que chegou.** Baixe tudo do rascunho para outra pasta e compare com o `INDICE.txt`.
4. **Publique,** como a mais recente e nunca como prévia.
5. **Rode a linha num Mac que nunca teve o projeto,** antes de anunciar.
6. **Na primeira versão,** ponha no README [o texto que já está pronto](#o-texto-do-readme-para-o-dia).

```sh
# 1
gh release create v0.1.0 --draft --target COMMIT --title "APK Runtime 0.1.0" --notes-file notas.md
# 2
gh release upload v0.1.0 INDICE.txt AVISOS.txt instalar.sh *.dmg *.parte *.tar.xz
gh release upload v0.1.0 *.lista
# 3
gh release download v0.1.0 --dir outra-pasta
# 4
gh release edit v0.1.0 --draft=false --prerelease=false --latest
```

**Por que um rascunho.** Publicada, a versão passa a ser a que `releases/latest/download/instalar.sh` entrega. Se os arquivos fossem enviados depois, a linha falharia enquanto o DMG não chegasse. No rascunho, tudo aparece de uma vez.

**Por que a lista por último, mesmo assim.** Quem já tem o APK Runtime procura uma versão pela lista dela. Se um envio parar no meio e alguém publicar o rascunho por engano, sem a lista a versão não é anunciada.

**Por que nunca como prévia.** Para o GitHub, a mais recente é a última que não é prévia nem rascunho, pela data do commit ([documentação](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)). Marcada como prévia, a linha continuaria a instalar a versão de antes. A procura do Runtime também ignora as prévias ([`runtime.rs`](../../crates/instalador/src/origem/runtime.rs)).

**Vale ligar as versões imutáveis** nas configurações do repositório. Depois de publicada, nem quem tomasse a conta trocaria um arquivo ou a tag. Em troca, um arquivo esquecido passa a pedir uma versão nova ([documentação](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases)). É uma decisão do dono do projeto.

**Se uma versão sair com defeito,** publique outra, com o número maior. O Runtime instalado não aceita um número menor, e apagar a versão ruim não a tira de quem já a tem.

## O texto do README para o dia

O README diz hoje que não há versão para baixar. No dia da primeira, este texto entra antes de "Experimente", e o aviso "Não há binário" sai. O README em inglês recebe o do [guia em inglês](../en/guides/publicar-uma-versao.md#the-readme-text-for-the-day). Até lá, a linha dele não funciona.

```markdown
## Instale

Num Mac com Apple Silicon e macOS 14.4 ou mais novo, cole no Terminal:

    curl -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh | bash

O script baixa o APK Runtime desta página, confere, põe na pasta Aplicativos e abre a janela. Não
pede senha e não usa sudo. São 174 MB de download e 511 MB em disco. O guia conta como ler o script
antes e como remover tudo depois: docs/guias/instalar-e-abrir.md.

O APK Runtime não é notarizado pela Apple: o projeto não paga a conta de desenvolvedor dela. Por isso
o caminho é o Terminal, e não um DMG baixado pelo navegador, que o macOS recusaria abrir.
```

## Sem resposta ainda

- Nenhuma versão passou por estes passos. Os comandos do `gh` saem da ajuda dele e da documentação do GitHub, e nunca foram usados aqui.
- Ninguém rodou a linha num Mac limpo.

## Onde ler mais

- [Instalar e abrir](instalar-e-abrir.md): o que acontece com quem recebe a versão.
- [`crates/publicar`](../../crates/publicar/src/main.rs): o programa que assina.
- [`juntar_fontes.py`](../../scripts/juntar_fontes.py): os fontes que vão junto.
- [`teste_montar_versao.py`](../../scripts/teste_montar_versao.py): uma versão montada com uma chave de teste e instalada, até um app aberto.
