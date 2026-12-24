// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package j;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.VarHandle;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

/**
 * Cada instrução do DEX que lê, escreve ou passa uma referência, três vezes: na primeira o
 * interpretador resolve o alvo no caminho lento, e nas outras o acha no cache da thread.
 * scripts/teste_nterp.py confere no DEX que nenhuma dessas instruções ficou de fora.
 */
public final class CadaInstrucao {
  interface Forma {
    int lados();

    String nome(Object a, Object b, Object c, Object d, Object e, Object f);

    default Object propria() {
      return this;
    }
  }

  static class Base implements Forma {
    int i = 3;
    long l = 1L << 40;
    boolean z = true;
    byte b = -4;
    char c = 'ç';
    short s = -300;
    Object o = "objeto";
    volatile int vi = 5;
    volatile long vl = -(1L << 41);
    volatile boolean vz = true;
    volatile byte vb = -7;
    volatile char vc = 'ã';
    volatile short vs = -301;
    volatile Object vo = "volátil";

    static int si = 11;
    static long sl = 1L << 42;
    static boolean sz = true;
    static byte sb = -8;
    static char sc = 'é';
    static short ss = -302;
    static Object so = "estático";
    static volatile int svi = 13;
    static volatile long svl = 1L << 43;
    static volatile boolean svz = true;
    static volatile byte svb = -9;
    static volatile char svc = 'í';
    static volatile short svs = -303;
    static volatile Object svo = "estático volátil";

    @Override
    public int lados() {
      return 4;
    }

    @Override
    public String nome(Object a, Object b, Object c, Object d, Object e, Object f) {
      return "" + a + b + c + d + e + f;
    }

    private Object direta(Object a, Object b, Object c, Object d, Object e, Object f) {
      return f == null ? this : a;
    }

    private Object direta(Object a) {
      return a;
    }

    Object diretas() {
      return direta("x") == "x" ? direta("a", "b", "c", "d", "e", "f") : null;
    }

    static Object estatica(Object a, long b, Object c, double d, Object e, float f, Object g) {
      return b == 2L && d == 4.0 && f == 6.0f ? g : null;
    }
  }

  static final class Filha extends Base {
    @Override
    public int lados() {
      return super.lados() + 1;
    }

    @Override
    public String nome(Object a, Object b, Object c, Object d, Object e, Object f) {
      return "filha " + super.nome(a, b, c, d, e, f);
    }
  }

  /** O loadClass do app devolve a classe ao ART, que lê o objeto em C++. */
  static final class Carregador extends ClassLoader {
    int pedidos;

    Carregador(ClassLoader pai) {
      super(pai);
    }

    @Override
    protected Class<?> loadClass(String nome, boolean resolver) throws ClassNotFoundException {
      pedidos++;
      return super.loadClass(nome, resolver);
    }
  }

  private static int conferidos;

  private CadaInstrucao() {}

  static void igual(Object visto, Object esperado) {
    if (!esperado.equals(visto))
      throw new AssertionError(visto + " em vez de " + esperado);
    conferidos++;
  }

  static void campos(Base d) {
    igual(d.i + " " + d.l + " " + d.z + " " + d.b + " " + d.c + " " + d.s,
        "3 1099511627776 true -4 ç -300");
    igual(d.vi + " " + d.vl + " " + d.vz, "5 -2199023255552 true");
    igual(d.vb + " " + d.vc + " " + d.vs, "-7 ã -301");
    Object antes = d.o;
    Object volatilAntes = d.vo;
    d.o = new int[] {1};
    d.vo = d.o;
    igual(((int[]) d.vo).length, 1);
    d.o = null;
    igual(d.o == null, true);
    d.o = antes;
    d.vo = volatilAntes;
    d.i = d.i;
    d.l = d.l;
    d.z = d.z;
    d.b = d.b;
    d.c = d.c;
    d.s = d.s;
    d.vi = d.vi;
    d.vl = d.vl;
    d.vz = d.vz;
    d.vb = d.vb;
    d.vc = d.vc;
    d.vs = d.vs;
    igual(d.o + " " + d.vo, "objeto volátil");
  }

  static void estaticos() {
    igual(Base.si + " " + Base.sl + " " + Base.sz, "11 4398046511104 true");
    igual(Base.sb + " " + Base.sc + " " + Base.ss, "-8 é -302");
    igual(Base.svi + " " + Base.svl + " " + Base.svz, "13 8796093022208 true");
    igual(Base.svb + " " + Base.svc + " " + Base.svs, "-9 í -303");
    Object antes = Base.so;
    Object volatilAntes = Base.svo;
    Base.so = new long[2];
    Base.svo = Base.so;
    igual(((long[]) Base.svo).length, 2);
    Base.so = antes;
    Base.svo = volatilAntes;
    Base.si = Base.si;
    Base.sl = Base.sl;
    Base.sz = Base.sz;
    Base.sb = Base.sb;
    Base.sc = Base.sc;
    Base.ss = Base.ss;
    Base.svi = Base.svi;
    Base.svl = Base.svl;
    Base.svz = Base.svz;
    Base.svb = Base.svb;
    Base.svc = Base.svc;
    Base.svs = Base.svs;
    igual(Base.so + " " + Base.svo, "estático estático volátil");
  }

  static void matrizes(int n) {
    int[] i = {1, 2, 3, 4, 5, 6, 7};
    long[] l = new long[n];
    boolean[] z = new boolean[n];
    byte[] b = new byte[n];
    char[] c = new char[n];
    short[] s = new short[n];
    i[1] = i[2];
    l[1] = 1L << 44;
    z[1] = true;
    b[1] = -1;
    c[1] = 'ü';
    s[1] = -2;
    igual(i[1] + " " + l[1] + " " + z[1] + " " + b[1] + " " + c[1] + " " + s[1],
        "3 17592186044416 true -1 ü -2");
    Object[] o = new Object[n];
    Number[] numeros = new Integer[n];
    o[0] = "texto";
    o[1] = o[0];
    o[0] = null;
    numeros[0] = 7;
    igual(o[1], "texto");
    igual(numeros[0], 7);
    igual(o[0] == null, true);
    try {
      numeros[0] = 7.5;
      throw new AssertionError("gravou um Double num Integer[]");
    } catch (ArrayStoreException e) {
      igual(e.getMessage() != null, true);
    }
    String[] poucas = {"a", "b", o[1].toString()};
    String[] muitas = {"a", "b", "c", "d", "e", "f", o[1].toString()};
    igual(poucas[2] + muitas[6] + poucas.length + muitas.length, "textotexto37");
    try {
      igual(o[n], null);
      throw new AssertionError("leu fora da matriz");
    } catch (ArrayIndexOutOfBoundsException e) {
      igual(e.getMessage(), "length=" + n + "; index=" + n);
    }
  }

  static void tipos(Object forma, Object vetor, Object inteiros, Object nada) {
    igual(forma instanceof Forma, true);
    igual(forma instanceof Base, true);
    igual(forma instanceof Filha, true);
    igual(vetor instanceof Object[], true);
    igual(vetor instanceof CharSequence[], true);
    igual(inteiros instanceof Object[], false);
    igual(inteiros instanceof int[], true);
    igual(nada instanceof Forma, false);
    igual(((Base) forma).lados(), 5);
    igual(((Forma) forma).lados(), 5);
    igual(((Object[]) vetor).length, 1);
    igual(((CharSequence[]) vetor)[0].length(), 2);
    igual((Forma) nada == null, true);
    try {
      igual(((Filha) vetor).lados(), 5);
      throw new AssertionError("converteu um vetor em Filha");
    } catch (ClassCastException e) {
      igual(e.getMessage().contains("j.CadaInstrucao$Filha"), true);
    }
  }

  static void chamadas(Base base, Forma forma) {
    igual(base.nome(1, 2, 3, 4, 5, 6), "filha 123456");
    igual(forma.nome(1, 2, 3, 4, 5, 6), "filha 123456");
    igual(forma.propria() == base, true);
    igual(forma.hashCode() == base.hashCode(), true);
    igual(base.diretas(), "a");
    igual(Base.estatica("a", 2L, "c", 4.0, "e", 6.0f, "g"), "g");
    igual(new String(new char[] {'n', 'o', 'v', 'a'}, 1, 3), "ova");
    igual(new String("cópia"), "cópia");
    igual(Base.class.getSimpleName() + String[].class.getSimpleName(), "BaseString[]");
  }

  static void nulos(Base base, Forma forma, Object[] vetor, Throwable erro) {
    Runnable[] acessos = {()
                              -> base.lados(),
        ()
            -> forma.lados(),
        ()
            -> base.diretas(),
        ()
            -> igual(base.o, ""),
        ()
            -> base.o = "",
        ()
            -> base.vo = "",
        ()
            -> igual(vetor[0], ""),
        () -> vetor[0] = "", () -> igual(vetor.length, 0), () -> {synchronized (base){igual(0, 1);
  }
}
, () -> lancar(erro),
}
;
for (Runnable acesso : acessos) {
  try {
    acesso.run();
    throw new AssertionError("usou uma referência nula");
  } catch (NullPointerException e) {
    conferidos++;
  }
}
}

static <T extends Throwable> void lancar(Throwable erro) throws T {
  @SuppressWarnings("unchecked") T lancado = (T) erro;
  throw lancado;
}

static void travasEErros(Object trava) {
  synchronized (trava) {
    synchronized (trava) {
      igual(Thread.holdsLock(trava), true);
    }
    igual(Thread.holdsLock(trava), true);
  }
  igual(Thread.holdsLock(trava), false);
  Throwable erro = new IllegalStateException("lançado");
  try {
    CadaInstrucao.<RuntimeException>lancar(erro);
  } catch (IllegalStateException e) {
    igual(e == erro, true);
  }
}

static Object seis(Object a, Object b, Object c, Object d, Object e, Object f) {
  return f;
}

static void polimorficas(Base base) throws Throwable {
  MethodHandles.Lookup aqui = MethodHandles.lookup();
  MethodHandle curta = aqui.findVirtual(Base.class, "lados", MethodType.methodType(int.class));
  igual((int) curta.invokeExact(base), 5);
  MethodType de6 = MethodType.genericMethodType(6);
  MethodHandle longa = aqui.findStatic(CadaInstrucao.class, "seis", de6);
  igual(longa.invokeExact((Object) 1, (Object) 2, (Object) 3, (Object) 4, (Object) 5, (Object) "f"),
      "f");
  igual(longa.invoke("a", "b", "c", "d", "e", "conversão").toString(), "conversão");
  igual((long) curta.invoke((Filha) base), 5L);
  VarHandle campo = aqui.findVarHandle(Base.class, "o", Object.class);
  Object antes = campo.getAndSet(base, (Object) "trocado");
  igual((Object) campo.getVolatile(base), "trocado");
  igual(campo.compareAndSet(base, (Object) "trocado", antes), true);
}

static void doCppParaOJava(Carregador carregador) throws Exception {
  igual(Class.forName("j.CadaInstrucao$Base", true, carregador).getSimpleName(), "Base");
  igual(Class.forName("[Lj.CadaInstrucao$Filha;", false, carregador)
            .getComponentType()
            .getSimpleName(),
      "Filha");
  igual(carregador.pedidos > 0, true);
  InvocationHandler responde = (Object p, Method m,
      Object[] a) -> m.getReturnType() == int.class ? Integer.valueOf(77) : a[5];
  Forma forma = (Forma) Proxy.newProxyInstance(carregador, new Class<?>[] {Forma.class}, responde);
  igual(forma.lados(), 77);
  igual(forma.nome(1, 2, 3, 4, 5, "pelo proxy"), "pelo proxy");
  Method nome = Forma.class.getMethod(
      "nome", Object.class, Object.class, Object.class, Object.class, Object.class, Object.class);
  igual(nome.invoke(new Filha(), 1, 2, 3, 4, 5, 6), "filha 123456");
  igual(String.format("%s %.2f %d", "texto", 1.5, 9L), "texto 1.50 9");
}

public static void main(String[] args) throws Throwable {
  Carregador carregador = new Carregador(CadaInstrucao.class.getClassLoader());
  for (int vez = 0; vez < 3; vez++) {
    Filha filha = new Filha();
    campos(filha);
    estaticos();
    matrizes(3 + vez);
    tipos(filha, new String[] {"ab"}, new int[] {1}, null);
    chamadas(filha, filha);
    nulos(null, null, null, null);
    travasEErros(new Object());
    polimorficas(filha);
    doCppParaOJava(carregador);
  }
  System.out.println("conferidos: " + conferidos);
}
}
