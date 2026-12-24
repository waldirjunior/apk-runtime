// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package d05;

import java.lang.reflect.Method;

/**
 * Uma matriz nova vem zerada, mesmo na memória de outra que já foi suja e coletada: das pequenas,
 * do RosAlloc, às que o ART põe no espaço de objetos grandes.
 */
public final class MatrizesNovas {
  private static final int[] TAMANHOS = {100, 3000, 13000, 16384, 20001, 70000, 300000, 2000000};
  private static final int VOLTAS = 60;

  private MatrizesNovas() {}

  public static void main(String[] args) throws ReflectiveOperationException {
    // O pedido do framework para o heap encolher, que devolve as páginas livres do RosAlloc.
    Class<?> classe = Class.forName("dalvik.system.VMRuntime");
    Object vm = classe.getMethod("getRuntime").invoke(null);
    Method encolher = classe.getMethod("trimHeap");
    for (int tamanho : TAMANHOS) {
      int sujas = 0;
      for (int volta = 0; volta < VOLTAS; volta++) {
        byte[][] matrizes = new byte[4][];
        for (int i = 0; i < matrizes.length; i++) {
          matrizes[i] = new byte[tamanho];
          for (byte b : matrizes[i]) {
            if (b != 0) {
              sujas++;
              break;
            }
          }
          java.util.Arrays.fill(matrizes[i], (byte) 0x5a);
        }
        matrizes = null;
        if (volta % 10 == 9)
          Runtime.getRuntime().gc();
        if (volta % 20 == 19)
          encolher.invoke(vm);
      }
      System.out.println(tamanho + " bytes: " + sujas + " sujas");
    }
  }
}
