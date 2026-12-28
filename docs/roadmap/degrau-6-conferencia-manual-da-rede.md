# Degrau 6: conferência manual da rede

**O que ainda falta conferir está num roteiro só, o do [aceite da Primeira entrega](aceite-da-primeira-entrega.md).** Este fica como referência de cada passo.

O que os testes automáticos não podem provar das metas D6.1 e D6.2 do [Degrau 6](degrau-6-primeira-entrega.md): a internet de verdade, a rede do Mac caindo e o aviso de rede local. Nenhum teste automático sai do computador.

Os comandos rodam na raiz do repositório, com o Runtime já compilado por `./verificar`. O passo 2 desliga o Wi-Fi por alguns segundos.

## 1. A internet, com as autoridades do Mac

```sh
R=/data/local/tmp/servicos
saida/pacote/apk-runtime --raiz /tmp/conferencia-da-rede instalar saida/apps/hello-rede/hello-rede.apk
saida/pacote/apk-runtime --raiz /tmp/conferencia-da-rede executar apkruntime.hellorede \
  --raiz-leitura "$R=$PWD/saida/services/dex" -- \
  -cp "$R/servicos.jar:$R/servicos-testes.jar" apkruntime.servicos.ConferenciaDaRede https://www.apple.com/
```

Esperado: `rede: WIFI, en0` (ou a interface em uso) e `https://www.apple.com/: 200, por TLS_…, cadeia até …`. Numa rede com inspeção de TLS da empresa, a cadeia termina na autoridade da empresa, e o pedido também dá 200.

## 2. A rede cai e volta

Com o comando do passo 1 rodando, desligar o Wi-Fi do Mac, e o cabo, se houver. Esperado: `rede: nenhuma` na hora, e `UnknownHostException`. Ligar de novo. Esperado: a rede de volta, e outro 200. Terminar com Ctrl+C e apagar `/tmp/conferencia-da-rede`.

## 3. O aviso de rede local

No pareamento (D6.3), com o Lançador do Orca Mobile aberto pelo Finder:

- parear com o Orca desktop **deste Mac**. Esperado: nenhum aviso do macOS;
- parear com o de **outro computador** da mesma rede. Esperado: um aviso, com o nome do app e a frase "Este app Android quer se conectar a outro aparelho ou computador da sua rede.". Depois de permitir, o app conecta, talvez só na segunda tentativa.

O que se vir aqui de diferente corrige o [ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md).
