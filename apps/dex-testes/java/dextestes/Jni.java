// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

/**
 * JNI contra uma biblioteca nativa do hospedeiro (jni/dextestes_jni.cc). Recebe o caminho
 * absoluto da biblioteca, para não depender de como cada VM monta o nome do arquivo. Cobre métodos
 * registrados por nome e por RegisterNatives, strings, vetores, campos, construção de objeto,
 * chamada de volta para Java, exceções nos dois sentidos e uma thread nativa anexada à VM.
 */
public final class Jni {
  private static volatile String nomeVistoPelaThreadNativa;

  private final int valor;

  private Jni(int valor) {
    this.valor = valor;
  }

  static final class Ponto {
    final int x;
    final int y;

    Ponto(int x, int y) {
      this.x = x;
      this.y = y;
    }
  }

  static native int soma(int a, int b);

  static native int registrada(int a);

  static native String inverte(String texto);

  static native long somaDoVetor(int[] valores);

  static native int chamaDeVolta(int x);

  static native void lanca(String mensagem);

  static native String capturaExcecaoDeJava();

  static native Ponto criaPonto(int x, int y);

  static native boolean versaoAoMenos16();

  static native boolean chamaDeOutraThread();

  native int leValor();

  static int dobro(int x) {
    return 2 * x;
  }

  static void falha() {
    throw new IllegalStateException("lancada em Java");
  }

  static void registraDaThreadNativa() {
    nomeVistoPelaThreadNativa = Thread.currentThread().getName();
  }

  public static void main(String[] args) {
    if (args.length != 1) {
      throw new IllegalArgumentException("uso: Jni <caminho absoluto da biblioteca>");
    }
    System.load(args[0]);
    System.out.println("soma: " + soma(2, 3) + " " + soma(Integer.MAX_VALUE, 1));
    System.out.println("RegisterNatives: " + registrada(20));
    System.out.println(
        "strings: " + inverte("jni") + " " + inverte("ação") + " [" + inverte("") + "]");
    System.out.println("vetor: " + somaDoVetor(new int[] {1, 2, 3, Integer.MAX_VALUE}) + " "
        + somaDoVetor(new int[0]));
    System.out.println("chamada de volta: " + chamaDeVolta(20));
    try {
      lanca("lancada no nativo");
      System.out.println("excecao do nativo: nao lancou");
    } catch (UnsupportedOperationException e) {
      System.out.println("excecao do nativo: " + e.getClass().getName() + ": " + e.getMessage());
    }
    System.out.println("excecao de Java capturada no nativo: " + capturaExcecaoDeJava());
    Ponto ponto = criaPonto(3, 4);
    System.out.println("objeto criado no nativo: " + ponto.getClass().getSimpleName() + " "
        + ponto.x + "," + ponto.y);
    System.out.println("campo de instancia: " + new Jni(77).leValor());
    System.out.println("versao JNI >= 1.6: " + versaoAoMenos16());
    System.out.println(
        "thread nativa anexada: " + chamaDeOutraThread() + " nome=" + nomeVistoPelaThreadNativa);
    System.out.println("MARCADOR d0 jni");
  }
}
