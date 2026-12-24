# Sonda: o Orca Mobile numa ferramenta existente

2026-12-17, num MacBook com Apple M4 e macOS 26.7.4. A **Sonda** é um experimento sem código do projeto. Ela abre o App âncora numa ferramenta que já existe, para ver onde ele quebra. A ferramenta foi o apksim, do Google, que vem com a Android CLI (versão 1.1.17205650) e é fechada. Aqui está só o que se observou de fora.

## O que aconteceu

O APK oficial `android-v0.0.78` instala, e o app encerra em `MainApplication.onCreate`, antes de qualquer tela. Foram quatro execuções, uma com janela, todas com o mesmo erro no log do app:

```
SoLoader: couldn't find DSO to load: libdl.so
```

O SoLoader, o carregador de bibliotecas do React Native, procura cada dependência de uma biblioteca como um arquivo, em `/system/lib64` e nas pastas do app. `libreactnative.so` depende de `libdl.so`, e não havia um arquivo com esse nome onde ele procura.

Em 2026-12-23, com a mesma versão da ferramenta, o resultado foi o mesmo.

## O que isso ensinou

- **O app precisa ver os arquivos do Android, e não só as funções.** Ter as funções de `libdl` no processo não basta. O Runtime passou a mostrar arquivos ELF de fachada em `/system/lib64` ([ADR 0018](../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md)).
- **Qualquer app React Native com o SoLoader deve passar por esse ponto.** É inferência: nenhum outro app foi testado.
- **O resto ficou sem resposta.** Hermes, Fabric, WebView e o terminal nunca chegaram a rodar ali. O React Native neste tipo de runtime seguiu como o maior risco do plano, até o [Degrau 3](../roadmap/degrau-3-react-native.md).
