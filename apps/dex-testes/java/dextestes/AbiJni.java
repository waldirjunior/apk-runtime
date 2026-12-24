// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;

/**
 * A convenção de chamada do JNI com muitos argumentos de tamanhos mistos (byte, short, char,
 * boolean, int, float, long, double e referência), além dos oito registradores de inteiros e dos
 * oito de ponto flutuante, em ordens que deixam cada argumento da pilha num alinhamento diferente:
 * métodos estáticos e de instância, normais, @FastNative e @CriticalNative, retornos de tipos
 * pequenos e a chamada no sentido contrário (nativo chamando Java com lista variável, com vetor de
 * jvalue e com va_list). Cada nativo devolve uma mistura de todos os argumentos, que o programa
 * compara com a mesma mistura calculada em Java. Recebe o caminho absoluto da biblioteca
 * (jni/dextestes_jni.cc). Na JVM do hospedeiro as anotações não valem e os nativos @CriticalNative
 * recebem o JNIEnv e a classe, como os normais; a biblioteca registra a variante de cada VM.
 */
public final class AbiJni {
  private final long base;

  private AbiJni(long base) {
    this.base = base;
  }

  // Os oito double ocupam os registradores de ponto flutuante e os seis int, com o JNIEnv e a
  // classe, os de inteiros: o resto vai para a pilha, intercalado.
  static native long estatico(double d1, double d2, double d3, double d4, double d5, double d6,
      double d7, double d8, int a1, int a2, int a3, int a4, int a5, int a6, byte b1, float f1,
      boolean z1, short s1, double d9, char c1, long j1, byte b2, int i1, String o1, float f2,
      boolean z2, char c2, long j2, short s2);

  @FastNative
  static native long rapido(double d1, double d2, double d3, double d4, double d5, double d6,
      double d7, double d8, int a1, int a2, int a3, int a4, int a5, int a6, byte b1, float f1,
      boolean z1, short s1, double d9, char c1, long j1, byte b2, int i1, String o1, float f2,
      boolean z2, char c2, long j2, short s2);

  // O long primeiro e os float esgotando os registradores antes dos tipos pequenos.
  native long deInstancia(long j0, int a1, int a2, int a3, int a4, int a5, float f1, float f2,
      float f3, float f4, float f5, float f6, float f7, float f8, boolean z1, double d1, byte b1,
      long j1, char c1, String o1, short s1, float f9, int i1);

  // Sem JNIEnv nem classe: os oito int ocupam todos os registradores de inteiros.
  @CriticalNative
  static native long critico(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8,
      double d1, double d2, double d3, double d4, double d5, double d6, double d7, double d8,
      boolean z1, byte b1, short s1, char c1, int i1, float f1, long j1, double d9, boolean z2,
      float f2, short s2);

  static native byte umByte(int x);

  static native char umChar(int x);

  static native short umShort(int x);

  static native boolean umBoolean(int x);

  @CriticalNative static native byte umByteCritico(int x);

  @CriticalNative static native char umCharCritico(int x);

  /** Repassa os argumentos a {@link #combina} por CallStaticLongMethod, ...A ou ...V (modo). */
  static native long reenvia(int modo, double d1, double d2, double d3, double d4, double d5,
      double d6, double d7, double d8, int a1, int a2, int a3, int a4, int a5, int a6, byte b1,
      float f1, boolean z1, short s1, double d9, char c1, long j1, byte b2, int i1, String o1,
      float f2, boolean z2, char c2, long j2, short s2);

  /** Mistura os retornos de byteDeJava, charDeJava, shortDeJava e booleanDeJava. */
  static native long pequenosDeJava();

  private static long mistura(long h, long v) {
    return h * 31 + v;
  }

  static long combina(double d1, double d2, double d3, double d4, double d5, double d6, double d7,
      double d8, int a1, int a2, int a3, int a4, int a5, int a6, byte b1, float f1, boolean z1,
      short s1, double d9, char c1, long j1, byte b2, int i1, String o1, float f2, boolean z2,
      char c2, long j2, short s2) {
    long h = 17;
    for (double d : new double[] {d1, d2, d3, d4, d5, d6, d7, d8}) {
      h = mistura(h, Double.doubleToRawLongBits(d));
    }
    for (int a : new int[] {a1, a2, a3, a4, a5, a6}) {
      h = mistura(h, a);
    }
    h = mistura(h, b1);
    h = mistura(h, Float.floatToRawIntBits(f1));
    h = mistura(h, z1 ? 1 : 0);
    h = mistura(h, s1);
    h = mistura(h, Double.doubleToRawLongBits(d9));
    h = mistura(h, c1);
    h = mistura(h, j1);
    h = mistura(h, b2);
    h = mistura(h, i1);
    h = mistura(h, o1 == null ? -1 : o1.length());
    h = mistura(h, Float.floatToRawIntBits(f2));
    h = mistura(h, z2 ? 1 : 0);
    h = mistura(h, c2);
    h = mistura(h, j2);
    return mistura(h, s2);
  }

  long combinaDeInstancia(long j0, int a1, int a2, int a3, int a4, int a5, float f1, float f2,
      float f3, float f4, float f5, float f6, float f7, float f8, boolean z1, double d1, byte b1,
      long j1, char c1, String o1, short s1, float f9, int i1) {
    long h = mistura(17, base);
    h = mistura(h, j0);
    for (int a : new int[] {a1, a2, a3, a4, a5}) {
      h = mistura(h, a);
    }
    for (float f : new float[] {f1, f2, f3, f4, f5, f6, f7, f8}) {
      h = mistura(h, Float.floatToRawIntBits(f));
    }
    h = mistura(h, z1 ? 1 : 0);
    h = mistura(h, Double.doubleToRawLongBits(d1));
    h = mistura(h, b1);
    h = mistura(h, j1);
    h = mistura(h, c1);
    h = mistura(h, o1 == null ? -1 : o1.length());
    h = mistura(h, s1);
    h = mistura(h, Float.floatToRawIntBits(f9));
    return mistura(h, i1);
  }

  static long combinaCritico(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8,
      double d1, double d2, double d3, double d4, double d5, double d6, double d7, double d8,
      boolean z1, byte b1, short s1, char c1, int i1, float f1, long j1, double d9, boolean z2,
      float f2, short s2) {
    long h = 17;
    for (int a : new int[] {a1, a2, a3, a4, a5, a6, a7, a8}) {
      h = mistura(h, a);
    }
    for (double d : new double[] {d1, d2, d3, d4, d5, d6, d7, d8}) {
      h = mistura(h, Double.doubleToRawLongBits(d));
    }
    h = mistura(h, z1 ? 1 : 0);
    h = mistura(h, b1);
    h = mistura(h, s1);
    h = mistura(h, c1);
    h = mistura(h, i1);
    h = mistura(h, Float.floatToRawIntBits(f1));
    h = mistura(h, j1);
    h = mistura(h, Double.doubleToRawLongBits(d9));
    h = mistura(h, z2 ? 1 : 0);
    h = mistura(h, Float.floatToRawIntBits(f2));
    return mistura(h, s2);
  }

  static byte byteDeJava() {
    return (byte) -2;
  }

  static char charDeJava() {
    return '\uFFFD';
  }

  static short shortDeJava() {
    return (short) -2;
  }

  static boolean booleanDeJava() {
    return true;
  }

  private static void conferir(String rotulo, long nativo, long esperado) {
    System.out.println(rotulo + ": "
        + (nativo == esperado ? "ok" : "ERRADO: nativo " + nativo + ", esperado " + esperado));
  }

  public static void main(String[] args) {
    if (args.length != 1) {
      throw new IllegalArgumentException("uso: AbiJni <caminho absoluto da biblioteca>");
    }
    System.load(args[0]);

    long esperado = combina(1.5, -2.25, 3e10, -4e-10, 5.0, Double.MIN_VALUE, -7.75, 8.125, -1, 2,
        -3, 4, -5, 6, (byte) -7, -1.5f, true, (short) -1234, Math.PI, '\uFFFE', 0x123456789ABCDEFL,
        (byte) 127, -99, "três", 2.5e-3f, false, 'x', Long.MIN_VALUE + 7, Short.MAX_VALUE);
    conferir("estático normal",
        estatico(1.5, -2.25, 3e10, -4e-10, 5.0, Double.MIN_VALUE, -7.75, 8.125, -1, 2, -3, 4, -5, 6,
            (byte) -7, -1.5f, true, (short) -1234, Math.PI, '\uFFFE', 0x123456789ABCDEFL,
            (byte) 127, -99, "três", 2.5e-3f, false, 'x', Long.MIN_VALUE + 7, Short.MAX_VALUE),
        esperado);
    conferir("estático @FastNative",
        rapido(1.5, -2.25, 3e10, -4e-10, 5.0, Double.MIN_VALUE, -7.75, 8.125, -1, 2, -3, 4, -5, 6,
            (byte) -7, -1.5f, true, (short) -1234, Math.PI, '\uFFFE', 0x123456789ABCDEFL,
            (byte) 127, -99, "três", 2.5e-3f, false, 'x', Long.MIN_VALUE + 7, Short.MAX_VALUE),
        esperado);
    long nulo = combina(1.5, -2.25, 3e10, -4e-10, 5.0, Double.MIN_VALUE, -7.75, 8.125, -1, 2, -3, 4,
        -5, 6, (byte) -128, Float.NaN, false, Short.MIN_VALUE, -0.0, '\0', -1L, (byte) -1,
        Integer.MIN_VALUE, null, -0.0f, true, '\u0080', 0L, (short) -1);
    conferir("estático normal com nulo",
        estatico(1.5, -2.25, 3e10, -4e-10, 5.0, Double.MIN_VALUE, -7.75, 8.125, -1, 2, -3, 4, -5, 6,
            (byte) -128, Float.NaN, false, Short.MIN_VALUE, -0.0, '\0', -1L, (byte) -1,
            Integer.MIN_VALUE, null, -0.0f, true, '\u0080', 0L, (short) -1),
        nulo);

    AbiJni objeto = new AbiJni(0x7EADBEEFL);
    conferir("de instância",
        objeto.deInstancia(-42L, 1, -2, 3, -4, 5, 0.5f, -1.25f, 3e7f, -4e-7f, 5f, -6f, 7.5f,
            Float.MIN_VALUE, true, -9.5e100, (byte) -100, 0x7FFFFFFFFFL, '\u00e7', "ab", (short) -2,
            1e-3f, -77),
        objeto.combinaDeInstancia(-42L, 1, -2, 3, -4, 5, 0.5f, -1.25f, 3e7f, -4e-7f, 5f, -6f, 7.5f,
            Float.MIN_VALUE, true, -9.5e100, (byte) -100, 0x7FFFFFFFFFL, '\u00e7', "ab", (short) -2,
            1e-3f, -77));

    conferir("estático @CriticalNative",
        critico(-1, 2, -3, 4, -5, 6, -7, 8, 1.5, -2.5, 3.5, -4.5, 5.5, -6.5, 7.5, -8.5, true,
            (byte) -9, (short) 30000, '\uABCD', -11, -12.5f, Long.MAX_VALUE - 13, 1e-300, false,
            14.25f, (short) -15),
        combinaCritico(-1, 2, -3, 4, -5, 6, -7, 8, 1.5, -2.5, 3.5, -4.5, 5.5, -6.5, 7.5, -8.5, true,
            (byte) -9, (short) 30000, '\uABCD', -11, -12.5f, Long.MAX_VALUE - 13, 1e-300, false,
            14.25f, (short) -15));

    System.out.println("byte do nativo: " + umByte(0x1FF) + " " + umByte(0x80));
    System.out.println("char do nativo: " + (int) umChar(0x1FFFF) + " " + (int) umChar(0x8000));
    System.out.println("short do nativo: " + umShort(0x18000) + " " + umShort(-1));
    System.out.println("boolean do nativo: " + umBoolean(0x100) + " " + umBoolean(0x101));
    System.out.println(
        "byte do @CriticalNative: " + umByteCritico(0x1FF) + " " + umByteCritico(0x7F));
    System.out.println("char do @CriticalNative: " + (int) umCharCritico(0x1FFFF));

    String[] modos = {"lista variável", "vetor de jvalue", "va_list"};
    for (int modo = 0; modo < modos.length; modo++) {
      conferir("nativo chamando Java por " + modos[modo],
          reenvia(modo, 1.5, -2.25, 3e10, -4e-10, 5.0, Double.MIN_VALUE, -7.75, 8.125, -1, 2, -3, 4,
              -5, 6, (byte) -7, -1.5f, true, (short) -1234, Math.PI, '\uFFFE', 0x123456789ABCDEFL,
              (byte) 127, -99, "três", 2.5e-3f, false, 'x', Long.MIN_VALUE + 7, Short.MAX_VALUE),
          esperado);
    }
    long pequenos =
        mistura(mistura(mistura(mistura(17, byteDeJava()), charDeJava()), shortDeJava()),
            booleanDeJava() ? 1 : 0);
    conferir("tipos pequenos de Java no nativo", pequenosDeJava(), pequenos);
    System.out.println("MARCADOR d0 abi-jni");
  }
}
