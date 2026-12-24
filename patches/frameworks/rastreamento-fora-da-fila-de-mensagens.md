# O rastreamento fora da fila de mensagens

**O que muda.** `android.os.MessageQueue` e `android.os.Looper`, do `android-all`, saem da montagem do framework sem as quatro chamadas de rastreamento do `PerfettoTrace`: em `incAndTraceMessageCount`, em `traceMessageCount` e duas em `loopOnce`. As instruções delas viram `nop`, e o resto dos dois arquivos fica igual, byte a byte.

**Motivo.** O Android 16 rastreia cada mensagem atrás da opção `perfettoSdkTracingV2`, que no `android-all` é a constante `false`. Mesmo desligada, cada mensagem percorre um construtor de eventos que não faz nada, e isso é cerca de um terço das chamadas de Java dela. Com o Orca Mobile parado, são 10% de todas as instruções ([medida](../../docs/pesquisa/desempenho-do-java.md#o-app-parado-medido-de-novo)). Vale para todo app.

**O que não muda.** O número de cada mensagem (`Message.mEventId`) e o nome de quem a enviou continuam gravados. Nada que o app veja muda.

**Como.** `compilacao/ferramentas/rastreamento.py`, chamado por `scripts/compilar-framework`. A montagem para, com o motivo, se uma versão nova do framework:

- ligar a opção, ou trocá-la de lugar;
- tiver um comando de rastreamento a mais, a menos ou noutro método;
- puser dentro de um comando uma instrução ou uma chamada que possa ter outro efeito.

Os testes estão em `scripts/teste_framework_art.py`, na classe `Rastreamento`.

**Origem:** própria.
