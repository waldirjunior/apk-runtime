// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package b5;

import android.graphics.Typeface;
import android.os.SharedMemory;

/**
 * Programa de medição da B.5: o custo, no início do processo, de carregar o libandroid_runtime (com
 * o libhwui e o registro dos nativos de android.graphics) e de montar o mapa de fontes do sistema,
 * como o handleBindApplication monta sem mapa serializado. Com "biblioteca", só carrega a
 * biblioteca; com "fontes", carrega e monta o mapa. Imprime o tempo de cada passo em milissegundos.
 */
public final class CustoDoInicio {
  private CustoDoInicio() {}

  public static void main(String[] args) throws Exception {
    long inicio = System.nanoTime();
    System.loadLibrary("android_runtime");
    long biblioteca = System.nanoTime();
    System.out.printf("biblioteca: %.1f ms%n", (biblioteca - inicio) / 1e6);
    if (args[0].equals("fontes")) {
      Typeface.setSystemFontMap((SharedMemory) null);
      System.out.printf("mapa de fontes: %.1f ms%n", (System.nanoTime() - biblioteca) / 1e6);
    }
  }
}
