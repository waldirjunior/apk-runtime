# Aceite da Primeira entrega

O roteiro único do que falta conferir para fechar os Degraus [3](degrau-3-react-native.md), [5](degrau-5-orca-tela-inicial.md) e [6](degrau-6-primeira-entrega.md). Quem o segue é o coordenador, e a saída é mostrada ao dono do projeto ([`qualidade.md`](../qualidade.md)). O aceite é do dono (portão P6).

Ele junta o que estava espalhado pelas conferências manuais desses Degraus e tem três partes: a que um programa faz sozinho, a que precisa de alguém no Mac e a que precisa reiniciar. As conferências antigas continuam valendo como referência de cada passo.

**O que não se repete.** O dono do projeto já aceitou, em 2026-12-24, com o Orca dele e no commit `f9dd045`: parear colando o código, abrir o terminal, digitar, copiar, colar e mudar o tamanho da janela (D6.3 a D6.6). Aceitou também o visual da tela inicial (D5.8).

## Preparo

Na raiz do repositório, no commit a aceitar, com o build feito por `./verificar`:

```sh
cut -c1-7 saida/pacote/commit             # anotar: o aceite vale para este pacote
scripts/baixar-binarios --com-opcionais   # os dois APKs oficiais, conferidos por SHA-256
```

## 1. O que um programa faz sozinho

```sh
tests/degrau-6-primeira-entrega/aceite.sh        # cerca de 4 minutos
tests/degrau-6-primeira-entrega/aceite.sh 10     # com os dez minutos de uso
```

Usa o APK oficial, um servidor do Orca isolado e uma Instalação, um Lançador e um chaveiro temporários por passo. Não toca no Orca nem no app de ninguém, não toma o foco e funciona com a tela bloqueada. Precisa do Orca instalado em `/Applications`. A saída fica em `saida/integracao-degrau-6/aceite.txt`, e a última linha diz se todos passaram.

| Passo | O que confere | Vem de |
|---|---|---|
| `rede` | A rede cai e volta, e dá lugar a outra com outro endereço, que é o que uma VPN faz. O terminal responde de novo, na mesma sessão | D6.2, conferência do pareamento |
| `reabrir` | Fecha sem deixar processo e abre ainda pareado, na mesma sessão, duas vezes | D6.5, passos 7 e 10 do Degrau 6 |
| `atualizar` | Recusa o APK de outro app, com o motivo. Atualiza da 0.0.78 para a 0.0.82 e volta para a 0.0.78, pareado a cada passo | D6.7, passos 8 e 9 |
| `remover` | Remove o app pareado: nada fica da Instalação, do Lançador, do chaveiro, dos processos nem da Biblioteca do usuário | D6.11, passo 11 |
| `uso` | Digita, enche o terminal de saída e muda o tamanho da janela sem parar. Mede a memória, as instruções e a CPU | D6.12, passo 6 |

Cada passo também roda sozinho, com `aceite.py PASSO`, em cerca de um minuto.

## 2. O que precisa de alguém no Mac

Com o app do dono do projeto, já pareado com o Orca dele. Leva cerca de 30 minutos, dez deles de uso livre.

**Antes:** `saida/pacote/apk-runtime runtime instalar` põe em vigor o Runtime deste build para todos os apps instalados. `runtime voltar` desfaz.

| # | O que fazer | Esperado |
|---|---|---|
| 2.1 | Abrir o Orca de `~/Applications` pelo Finder e olhar o ícone no Finder e no Dock | O ícone e o nome do app. Abre pareado, sem pedir o código e sem aviso do macOS |
| 2.2 | Com um terminal aberto, desligar o Wi-Fi por dez segundos e ligar | O terminal responde de novo em poucos segundos, na mesma sessão |
| 2.3 | Trocar para outra rede Wi-Fi que também alcance este Mac e voltar | O mesmo. O app não pode ficar parado com o terminal antigo na tela |
| 2.4 | Ligar a VPN, usar o terminal, desligar e usar de novo | O mesmo, a cada vez. Se este Mac não usa VPN, anotar que não se aplica |
| 2.5 | Fechar a tampa por um minuto e abrir | O terminal responde de novo. Anotar em quantos segundos |
| 2.6 | Rodar `tests/degrau-6-primeira-entrega/acompanhar_uso.py` e usar o app por dez minutos, à vontade: terminal, lista de agentes, troca de abas | O programa termina sem `FALHA`: a mediana da memória fica até 700 MB. Nada de ventoinha nem engasgo. Guardar as duas últimas linhas |
| 2.7 | Rolar uma lista com dois dedos e soltar no meio do movimento | A inércia do macOS, uma vez só, e para sozinha |
| 2.8 | Em **Sobre**, **Verificar atualizações** e depois **orca.dev** | Uma resposta sobre a versão, e a página no navegador, uma vez por clique |
| 2.9 | Com **Aparência** em **Sistema**, mudar a aparência do Mac para Escuro e de volta | A barra da janela e o app mudam juntos, sem voltar para a tela inicial |
| 2.10 | Pôr o inglês em primeiro em Ajustes do Sistema, Geral, Idioma e Região, sem reiniciar, e voltar | O app troca de idioma em alguns segundos, sem fechar |
| 2.11 | Minimizar a janela por um minuto, com o Monitor de Atividade aberto, e reabrir | CPU perto de zero. Volta com o conteúdo certo e responde ao primeiro clique |
| 2.12 | Fechar a janela. Em 5 s, `pgrep -fl 'MacOS/lancador\|processo-do-app\|auxiliar-do-cef'` | Nenhuma linha do Orca |

O 2.12 lista também os apps do Runtime que estiverem abertos por outro motivo: o caminho de cada um diz qual é.

**Com outro computador na rede**, se houver um com o Orca: parear com ele. Esperado: um aviso do macOS sobre a rede local, com o nome do app. O pareamento com o Orca deste Mac não pode dar esse aviso ([ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)).

## 3. O que precisa reiniciar

A abertura a frio: três reinicializações, cerca de dois minutos cada, sem ninguém tocar no app. **Feita uma vez em 2026-12-29, e o dono do projeto aceitou que valha essa medida só.** O passo a passo fica para quem quiser repetir.

```sh
tests/degrau-3-react-native/medir-abertura-a-frio.sh
```

1. Rodar uma vez **antes** de reiniciar. O script instala os dois apps numa pasta de `saida/`, abre cada um uma vez e pede para reiniciar.
2. Reiniciar, entrar, abrir só o Terminal e rodar de novo. Repetir três vezes.
3. A última linha dá a mediana do Orca Mobile a frio. Esperado: até 3 s.

**Do preparo à terceira reinicialização, não rodar `./verificar` nem `scripts/empacotar` nesta árvore.** Os dois refazem `saida/pacote`. O script só compara o commit do pacote: com o mesmo commit, ele não percebe a troca e mede arquivos que o macOS ainda não conferiu. Se aconteceu, apagar `saida/abertura-a-frio` e recomeçar do passo 1.

O Orca Mobile abre primeiro, com nada na memória. O `rn-template` abre em seguida, já com o Runtime carregado, e o tempo dele não é a frio.

## Registro

| Campo | Valor |
|---|---|
| Data e pacote | 2026-12-28, `b3485a1`, versão `b3485a1321c6-f23a2a1fe792` |
| Parte 1, última linha de `aceite.txt` | "algum passo do aceite falhou", pelo `atualizar`. Rodados um de cada vez, os quatro passos passam, duas vezes cada, e é assim que esta parte vale. Juntos, falharam em 18 de 68 execuções: 16 porque o macOS confere a cópia nova do Runtime de cada passo, e 2 porque a lista do Orca se move entre a leitura da posição e o toque. As duas causas são do teste. Consertado ele, os quatro juntos passaram em 40 execuções seguidas ([detalhe](../medicoes/primeira-entrega.md#os-passos-do-aceite)). O uso de 10 minutos passou, com mediana de 681 MB, pico de 754 e 524 MB trinta segundos depois |
| Parte 2, passos fora do esperado | Nenhum no que o dono do projeto testou no app dele, até 2026-12-29. Não foi anotado passo por passo |
| 2.5, segundos até o terminal responder | |
| 2.6, as duas últimas linhas | |
| Parte 3, mediana a frio | 2,26 s, de uma medida só, em 2026-12-29, no pacote `b3485a1` ([detalhe](../medicoes/primeira-entrega.md#a-abertura-a-frio)) |
| Aceite do dono do projeto (P6) | Em aberto, enquanto ele usa o app. Em 2026-12-29 ele aceitou a medida única a frio e os 59,3 e 59,4 quadros por segundo |

## O que este roteiro não prova

- **O relay da Orca,** para parear fora da rede local. Nenhum teste nem passo daqui o usa.
- **A assinatura com Developer ID e a notarização (D6.10),** que ficam de fora: a conta da Apple não será aberta.
- **Outro Mac e outra versão do macOS.** Tudo foi medido num MacBook com M4.
