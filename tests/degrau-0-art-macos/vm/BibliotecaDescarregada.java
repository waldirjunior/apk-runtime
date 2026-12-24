// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package d05;

import android.system.Os;
import dalvik.system.PathClassLoader;
import java.io.BufferedReader;
import java.io.FileReader;
import java.lang.ref.WeakReference;

/**
 * Um carregador de classes do primeiro argumento carrega a biblioteca do segundo e é coletado, o
 * que a tira da memória; depois, o ambiente do processo muda.
 */
public final class BibliotecaDescarregada {
  private BibliotecaDescarregada() {}

  /** A classe que o outro carregador define, dona da biblioteca. */
  public static final class Dona {
    private Dona() {}

    public static void carregar(String biblioteca) {
      System.load(biblioteca);
    }
  }

  private static WeakReference<ClassLoader> carregar(String[] args) throws Exception {
    ClassLoader carregador = new PathClassLoader(args[0], null);
    Class<?> dona = carregador.loadClass("d05.BibliotecaDescarregada$Dona");
    dona.getMethod("carregar", String.class).invoke(null, args[1]);
    return new WeakReference<>(carregador);
  }

  public static void main(String[] args) throws Exception {
    WeakReference<ClassLoader> carregador = carregar(args);
    for (int i = 0; i < 20 && carregador.get() != null; i++) {
      Runtime.getRuntime().gc();
      System.runFinalization();
    }
    Runtime.getRuntime().gc();
    System.out.println(carregador.get() == null ? "carregador coletado" : "carregador vivo");
    Os.setenv("APOS", "1", true);
    System.out.println("ambiente: " + Os.getenv("APOS"));
  }
}
