// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package j;

import java.io.IOException;

/**
 * Um laço só com contas, que cada interpretador executa com um número próprio de instruções da
 * máquina. Espera uma letra na entrada antes dele e outra depois, para quem mede contar só o laço.
 */
public final class Laco {
  private Laco() {}

  public static void main(String[] args) throws IOException {
    int voltas = 20_000_000;
    System.out.println(voltas);
    System.in.read();
    int soma = 0;
    for (int i = 0; i < voltas; i++) soma = soma * 31 + (i ^ soma);
    System.out.println(soma);
    System.in.read();
  }
}
