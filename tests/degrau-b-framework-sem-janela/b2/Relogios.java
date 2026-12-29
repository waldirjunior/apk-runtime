// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package b2;

import android.os.SystemClock;

/**
 * Programa dos relógios do framework (Degrau B, B.6): SystemClock.uptimeMillis e System.nanoTime
 * são o mesmo relógio, que para com o aparelho dormindo, e SystemClock.elapsedRealtimeNanos conta o
 * sono a mais; nenhum recua. O Choreographer e a fila de mensagens comparam o uptimeMillis com o
 * nanoTime (patches/system/core/0001). Imprime uma linha por conferência e, no fim, uma leitura do
 * nanoTime e uma do elapsedRealtimeNanos, que o teste compara com os relógios do macOS.
 */
public final class Relogios {
  private static final int AMOSTRAS = 2000;
  // Cada relógio arredonda para baixo a conta dos ciclos do processador.
  private static final long ARREDONDAMENTO_NS = 1;

  private Relogios() {}

  private static void conferir(boolean condicao, String descricao) {
    System.out.println((condicao ? "ok " : "FALHA ") + descricao);
  }

  public static void main(String[] args) throws InterruptedException {
    System.loadLibrary("android_runtime");
    long uptimeAnterior = Long.MIN_VALUE;
    long realAnterior = Long.MIN_VALUE;
    long nanoAnterior = Long.MIN_VALUE;
    boolean naoRecuam = true;
    boolean uptimeEntreOsNanos = true;
    long menorSono = Long.MIN_VALUE;
    long maiorSono = Long.MAX_VALUE;
    for (int i = 0; i < AMOSTRAS; i++) {
      // O processo pode perder a vez entre duas leituras: a do meio fica entre dois nanoTime, por
      // mais que ele demore a voltar.
      long antes = System.nanoTime();
      long uptime = SystemClock.uptimeMillis();
      long real = SystemClock.elapsedRealtimeNanos();
      long depois = System.nanoTime();
      naoRecuam &= antes >= nanoAnterior && uptime >= uptimeAnterior && real >= realAnterior;
      uptimeEntreOsNanos &= uptime >= antes / 1_000_000L && uptime <= depois / 1_000_000L;
      menorSono = Math.max(menorSono, real - depois);
      maiorSono = Math.min(maiorSono, real - antes);
      nanoAnterior = depois;
      uptimeAnterior = uptime;
      realAnterior = real;
      if (i % 500 == 0) {
        Thread.sleep(2);
      }
    }
    conferir(naoRecuam, "nenhum dos três recua em " + AMOSTRAS + " leituras");
    conferir(uptimeEntreOsNanos, "uptimeMillis é o System.nanoTime em milissegundos");
    // Um sono só, o mesmo em todas as leituras.
    conferir(maiorSono >= 0 && menorSono <= maiorSono + ARREDONDAMENTO_NS,
        "elapsedRealtimeNanos soma o tempo dormido ao System.nanoTime");
    long inicio = SystemClock.uptimeMillis();
    Thread.sleep(200);
    long antes = System.nanoTime() / 1_000_000L;
    long uptime = SystemClock.uptimeMillis();
    long depois = System.nanoTime() / 1_000_000L;
    conferir(uptime - inicio >= 200 && uptime >= antes && uptime <= depois,
        "200 ms de espera contam igual nos dois relógios");
    System.out.println(System.nanoTime() + " " + SystemClock.elapsedRealtimeNanos());
  }
}
