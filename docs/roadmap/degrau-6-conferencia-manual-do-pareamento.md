# Degrau 6: conferência manual do pareamento e do terminal

**O que ainda falta conferir está num roteiro só, o do [aceite da Primeira entrega](aceite-da-primeira-entrega.md).** Este fica como referência de cada passo.

As metas D6.3 a D6.6 do [Degrau 6](degrau-6-primeira-entrega.md) com o Orca desktop de verdade. O teste automático (`tests/degrau-6-primeira-entrega/pareamento.sh`) faz os mesmos passos contra um servidor de teste isolado; aqui entram o que ele não alcança: o Orca em uso, o endereço da rede local e o app aberto pelo Finder.

Os comandos rodam na raiz do repositório, com o Runtime já compilado por `./verificar`. O código de pareamento dá acesso ao terminal deste Mac: não o cole em conversa, nota ou captura de tela.

## 1. Instalar e abrir

```sh
scripts/baixar-binarios --com-opcionais
saida/pacote/apk-runtime runtime instalar
saida/pacote/apk-runtime instalar fontes/aplicativos/orca-mobile-android-v0.0.78.apk
```

O segundo comando põe em vigor o Runtime deste build, e todos os apps instalados passam a abrir com ele ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)).

Abrir o **Orca** de `~/Applications`, pelo Finder. Esperado: a tela "Connect your computer". Agora com rede, o app consulta `api.github.com` e pode avisar que há versão nova.

## 2. Parear

No Orca desktop, em **Settings → Mobile**, gerar o código e copiar. No app, **Paste code**, colar com Cmd+V e **Save**. Esperado: a pergunta "How should sessions open?". Escolher **Keep terminal** e depois **Not now**. O app abre este computador, com a lista de projetos.

Se o macOS pedir permissão de rede local, anotar: pelo [ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md) não deve pedir para o Orca deste mesmo Mac.

## 3. Terminal

Escolher um workspace, **New tab** e **Terminal**. Esperado: o prompt. A letra aparece pequena por um instante, até o app medir a largura.

- `echo ação` e Enter. Esperado: `ação`.
- `sleep 100`, Enter e Ctrl+C. Esperado: o comando para.
- Copiar um texto em outro programa e colar com Cmd+V. Várias linhas entram juntas, separadas por espaço, porque o campo do app é de uma linha. O botão de colar da barra do app mantém as linhas.
- `vim` e `top`: a tela inteira desenhada, e a saída com `:q` e `q`.

## 4. Largura

`tput cols`, alargar a janela, clicar no terminal e `tput cols` de novo. Esperado: o número cresce. Com cerca de 700 pontos o app passa a mostrar a lista ao lado do terminal, e por isso o número pode ficar igual nesse ponto.

## 5. Cair e voltar

- Desligar o Wi-Fi por dez segundos e ligar. Esperado: o terminal responde de novo, na mesma sessão.
- Trocar de Wi-Fi, para outra rede que também alcance este Mac. Esperado: o mesmo, em poucos segundos. O endereço muda, e o app não pode ficar parado com o terminal antigo na tela.
- Fechar a tampa por um minuto e abrir. Esperado: o mesmo. Anotar em quantos segundos o terminal responde: no teste, com a rede trocada, leva 1,8 s.
- Se este Mac usa VPN, ligar e desligar. Esperado: o mesmo, a cada vez.
- Fechar o app e abrir. Esperado: ainda pareado, sem pedir o código.

## 6. Encerrar

No Orca desktop, em **Settings → Mobile**, o aparelho pode ser removido. No terminal, `saida/pacote/apk-runtime remover dev.orca.app` apaga a Instalação, o Lançador e a chave do Keychain.
