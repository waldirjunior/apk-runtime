// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package j;

/** Um laço só com contas, que cada interpretador executa num ritmo próprio. */
public final class Laco {
  private Laco() {}

  public static void main(String[] args) {
    int soma = 0;
    for (int i = 0; i < 20_000_000; i++) soma = soma * 31 + (i ^ soma);
    System.out.println(soma);
  }
}
