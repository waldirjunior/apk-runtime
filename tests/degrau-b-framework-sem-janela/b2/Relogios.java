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
  // Tolerância entre os relógios: as três leituras de uma amostra não são simultâneas, e o
  // uptimeMillis é truncado ao milissegundo.
  private static final long TOLERANCIA_NS = 5_000_000L;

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
    long maiorDistanciaUptime = 0;
    long menorSono = Long.MAX_VALUE;
    long maiorSono = Long.MIN_VALUE;
    for (int i = 0; i < AMOSTRAS; i++) {
      long nano = System.nanoTime();
      long uptime = SystemClock.uptimeMillis();
      long real = SystemClock.elapsedRealtimeNanos();
      naoRecuam &= nano >= nanoAnterior && uptime >= uptimeAnterior && real >= realAnterior;
      maiorDistanciaUptime = Math.max(maiorDistanciaUptime, Math.abs(uptime * 1_000_000L - nano));
      menorSono = Math.min(menorSono, real - nano);
      maiorSono = Math.max(maiorSono, real - nano);
      nanoAnterior = nano;
      uptimeAnterior = uptime;
      realAnterior = real;
      if (i % 500 == 0) {
        Thread.sleep(2);
      }
    }
    conferir(naoRecuam, "nenhum dos três recua em " + AMOSTRAS + " leituras");
    conferir(maiorDistanciaUptime <= TOLERANCIA_NS,
        "uptimeMillis anda junto com System.nanoTime (até 5 ms de distância)");
    conferir(menorSono > -TOLERANCIA_NS && maiorSono - menorSono <= TOLERANCIA_NS,
        "elapsedRealtimeNanos soma o tempo dormido ao System.nanoTime");
    long inicioNano = System.nanoTime();
    long inicioUptime = SystemClock.uptimeMillis();
    Thread.sleep(200);
    long passouNano = (System.nanoTime() - inicioNano) / 1_000_000L;
    long passouUptime = SystemClock.uptimeMillis() - inicioUptime;
    conferir(passouUptime >= 200 && Math.abs(passouUptime - passouNano) <= 5,
        "200 ms de espera contam igual nos dois relógios");
    System.out.println(System.nanoTime() + " " + SystemClock.elapsedRealtimeNanos());
  }
}
