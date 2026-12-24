// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package d05;

import dalvik.system.DexFile;
import dalvik.system.PathClassLoader;
import java.lang.reflect.InvocationTargetException;

/** Define d05.Alvo a partir do DEX do primeiro argumento, no carregador do segundo, e a usa. */
public final class ClasseForaDoClasspath {
  private ClasseForaDoClasspath() {}

  @SuppressWarnings("deprecation")
  public static void main(String[] args) throws Exception {
    String nome = "d05.Alvo";
    Class<?> alvo = args[1].equals("nulo") ? new DexFile(args[0]).loadClass(nome, null)
                                           : new PathClassLoader(args[0], null).loadClass(nome);
    try {
      Object numero = alvo.getMethod("numero").invoke(null);
      System.out.println(alvo.getClassLoader().getClass().getSimpleName() + ": " + numero);
    } catch (VerifyError e) {
      System.out.println("VerifyError");
    } catch (InvocationTargetException e) {
      System.out.println(e.getCause());
    }
  }
}
