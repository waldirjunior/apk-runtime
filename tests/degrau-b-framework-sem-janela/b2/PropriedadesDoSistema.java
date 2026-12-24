// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package b2;

import android.os.SystemProperties;

/**
 * Programa da meta B.2: as propriedades do sistema que o processo recebe do
 * $ANDROID_ROOT/build.prop desde o início (patches/system/libbase/0002), com as regras do init: a
 * propriedade ro.* fica com o primeiro valor, as outras com o último, e a linha sem '=' não conta.
 * Recebe os nomes a ler e imprime "nome=valor" de cada um.
 */
public final class PropriedadesDoSistema {
  private PropriedadesDoSistema() {}

  public static void main(String[] args) {
    System.loadLibrary("android_runtime");
    for (String nome : args) {
      System.out.println(nome + "=" + SystemProperties.get(nome, "(ausente)"));
    }
  }
}
