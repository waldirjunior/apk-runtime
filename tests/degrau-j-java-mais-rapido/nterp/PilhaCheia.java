// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package j;

import java.lang.reflect.Proxy;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.IntUnaryOperator;

/**
 * Enche a pilha em cada tipo de thread e confere que a exceção chega e que a thread continua. A
 * recursão vai só por Java, por um Proxy e pela JNI. args[0] é a biblioteca de pilha_cheia.c.
 */
public final class PilhaCheia {
  private static final int VEZES = 3;
  private static final long KB = 1024;

  private PilhaCheia() {}

  static native void rodarNumaThreadNativa(Runnable tarefa, long pilha);

  static native int voltarAoJava(int fundo);

  static int descer(int fundo) {
    return descer(fundo + 1) + 1;
  }

  static final IntUnaryOperator PROXY = (IntUnaryOperator) Proxy.newProxyInstance(
      PilhaCheia.class.getClassLoader(), new Class<?>[] {IntUnaryOperator.class},
      (proxy, metodo, argumentos) -> peloProxy((Integer) argumentos[0]));

  static int peloProxy(int fundo) {
    return PROXY.applyAsInt(fundo + 1) + 1;
  }

  static int pelaJni(int fundo) {
    return voltarAoJava(fundo) + 1;
  }

  static boolean estourou(Runnable recursao) {
    try {
      recursao.run();
      return false;
    } catch (StackOverflowError e) {
      return true;
    }
  }

  static void encher(String onde) {
    int java = 0;
    int proxy = 0;
    int jni = 0;
    for (int i = 0; i < VEZES; i++) {
      if (estourou(() -> descer(0)))
        java++;
      if (estourou(() -> peloProxy(0)))
        proxy++;
      if (estourou(() -> pelaJni(0)))
        jni++;
    }
    System.out.println(onde + ": " + java + " " + proxy + " " + jni);
  }

  static void numaThread(String nome, long pilha) throws InterruptedException {
    Thread thread = new Thread(null, () -> encher(nome), nome, pilha);
    thread.start();
    thread.join();
  }

  public static void main(String[] args) throws Exception {
    System.load(args[0]);
    encher("main");
    numaThread("do Java, pilha padrão", 0);
    numaThread("do Java, 64 KB", 64 * KB);
    numaThread("do Java, 8 MB", 8192 * KB);
    ExecutorService executor = Executors.newSingleThreadExecutor();
    executor.submit(() -> encher("de executor")).get();
    executor.shutdown();
    rodarNumaThreadNativa(() -> encher("nativa, 128 KB"), 128 * KB);
    rodarNumaThreadNativa(() -> encher("nativa, 512 KB"), 512 * KB);
    rodarNumaThreadNativa(() -> encher("nativa, 8 MB"), 8192 * KB);
  }
}
