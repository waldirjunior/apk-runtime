# Guias por assunto

Estes guias contam o que o projeto aprendeu ao fazer um app Android rodar como app nativo do Mac, sem emulador e sem máquina virtual. Cada um trata de um assunto: o problema, o que se tentou, o que funcionou e por quê, as armadilhas, os números e o que continua sem resposta.

Eles são para quem sabe programar e não conhece o projeto. Cada afirmação técnica leva ao código, ao patch, ao teste ou à medição que a sustenta.

## Por onde começar

- Quer entender o todo: [visão geral](visao-geral.md).
- Está com um defeito parecido: [armadilhas](armadilhas.md), uma tabela de sintoma, causa e solução.
- Quer saber se é rápido: [desempenho](desempenho.md).

## Os guias

| Guia | A pergunta que ele responde |
|---|---|
| [Visão geral](visao-geral.md) | O que acontece do clique no ícone ao primeiro quadro? |
| [O ART no macOS](art-no-macos.md) | Como a máquina virtual do Android, com o coletor de lixo dela, roda no Mac? |
| [O framework sem o sistema](framework-sem-o-sistema.md) | Como as classes do Android funcionam sem os serviços do Android? |
| [Bibliotecas nativas](bibliotecas-nativas.md) | Como um arquivo `.so` do Android carrega num processo do macOS? |
| [Janela, desenho e quadros](janela-e-quadros.md) | Como a tela do app chega à janela, e por que 60 quadros por segundo foi difícil? |
| [WebView sobre CEF](webview-sobre-cef.md) | Como o Chromium atende o `WebView` do Android? |
| [React Native e Hermes](react-native-e-hermes.md) | O que um app React Native pede do Android? |
| [Isolamento e segredos](isolamento-e-segredos.md) | O que separa um app do resto do computador, e onde ficam as senhas dele? |
| [Rede e certificados](rede-e-certificados.md) | Como o app usa a rede do Mac, e em quem ele confia? |
| [Instalar e abrir](instalar-e-abrir.md) | Como um APK vira um app do Mac, e como ele é atualizado? |
| [Montar e publicar uma versão](publicar-uma-versao.md) | O que vai na página de uma versão, e em que ordem? |
| [Desempenho](desempenho.md) | Quanto custa, como se mediu, e que erros de medição foram cometidos? |
| [Testar um runtime](testar-um-runtime.md) | Como saber que está certo sem um Android ao lado? |
| [Licenças](licencas.md) | O que ficou de fora, e por quê? |
| [Agentes em paralelo](agentes-em-paralelo.md) | Como o projeto foi construído com agentes de programação? |
| [Windows e Linux](windows-e-linux.md) | O que se reaproveita em outros sistemas? |
| [Armadilhas](armadilhas.md) | Que defeitos custaram caro, e como reconhecê-los? |

## Como ler

- Um **Degrau** é uma etapa do projeto. O arquivo dele é o registro do que aconteceu, na ordem em que aconteceu. O guia resume o assunto e aponta para o registro ([roadmap](../roadmap/README.md)).
- Um **ADR** é uma decisão de arquitetura, com as opções recusadas ([`docs/adr/`](../adr)).
- Os termos do projeto estão no [glossário](../../GLOSSARY.md).
- Todo guia começa com uma linha de **Estado**, que diz o que funciona hoje. A seção **Sem resposta ainda** diz o que não foi provado.
- Os números são de um MacBook com Apple M4, na data que cada tabela diz.

## Em inglês

Os mesmos guias existem [em inglês](../en/guides/README.md), com os mesmos links e os mesmos números. O resto da documentação está só em português.

## Como manter

Quando uma mudança entra em `main` e altera o que um guia afirma, o guia muda junto, nas duas línguas. A verificação falha quando um guia muda numa só, e `scripts/guias_nas_duas_linguas.py --gravar` registra os dois textos depois de conferidos. Os números de desempenho ficam numa tabela só, em [desempenho](desempenho.md#os-números-de-hoje). Um guia não repete o registro do Degrau, e não o substitui.
