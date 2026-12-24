// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package d05;

/** Carregada em separado: scripts/teste_vm_art.py estraga o bytecode do método. */
public final class Alvo {
  private Alvo() {}

  public static int numero() {
    return 7;
  }
}
