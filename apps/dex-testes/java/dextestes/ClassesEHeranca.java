// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.util.ArrayList;
import java.util.List;
import java.util.function.IntBinaryOperator;
import java.util.function.Supplier;

/**
 * Classes e herança: ordem de inicialização, despacho virtual, interfaces e enums (JLS 8, 9, 12).
 */
public final class ClassesEHeranca {
  private static final List<String> ORDEM = new ArrayList<>();

  private ClassesEHeranca() {}

  static void registra(String evento) {
    ORDEM.add(evento);
  }

  static class Base {
    static {
      registra("Base.static");
    }

    {
      registra("Base.instancia");
    }

    String campo = "campo-base";
    final String nomeNoConstrutor;

    Base() {
      registra("Base()");
      nomeNoConstrutor = descreve();
    }

    String descreve() {
      return "base";
    }

    String quem() {
      return "Base";
    }

    static String estatico() {
      return "Base.estatico";
    }
  }

  static final class Derivada extends Base {
    static {
      registra("Derivada.static");
    }

    {
      registra("Derivada.instancia");
    }

    String campo = "campo-derivada";
    private String sufixo = "-derivada";

    Derivada() {
      registra("Derivada()");
    }

    @Override
    String descreve() {
      return "derivada" + sufixo;
    }

    @Override
    String quem() {
      return "Derivada<" + super.quem() + ">";
    }

    static String estatico() {
      return "Derivada.estatico";
    }
  }

  interface Saudacao {
    default String ola() {
      return "ola de Saudacao";
    }

    static String estatica() {
      return "metodo estatico de interface";
    }
  }

  interface Formal extends Saudacao {
    @Override
    default String ola() {
      return "bom dia, " + Saudacao.super.ola();
    }
  }

  static final class Pessoa implements Formal, Saudacao {}

  abstract static class Forma {
    abstract int area();

    final String resumo() {
      return getClass().getSimpleName() + "=" + area();
    }
  }

  static final class Retangulo extends Forma {
    private final int largura;
    private final int altura;

    Retangulo(int largura, int altura) {
      this.largura = largura;
      this.altura = altura;
    }

    @Override
    int area() {
      return largura * altura;
    }
  }

  static final class Quadrado extends Forma {
    private final int lado;

    Quadrado(int lado) {
      this.lado = lado;
    }

    @Override
    int area() {
      return lado * lado;
    }
  }

  enum Operacao {
    SOMA {
      @Override
      int aplica(int a, int b) {
        return a + b;
      }
    },
    PRODUTO {
      @Override
      int aplica(int a, int b) {
        return a * b;
      }
    };

    abstract int aplica(int a, int b);
  }

  static class Caixa<T> {
    private final T valor;

    Caixa(T valor) {
      this.valor = valor;
    }

    T pega() {
      return valor;
    }
  }

  static final class CaixaDeTexto extends Caixa<String> {
    CaixaDeTexto(String valor) {
      super(valor);
    }

    @Override
    String pega() {
      return "texto:" + super.pega();
    }
  }

  final class Interna {
    String le() {
      return "interna ve " + rotulo;
    }
  }

  private final String rotulo = "externa";

  static String sobrecarga(Object valor) {
    return "Object";
  }

  static String sobrecarga(String valor) {
    return "String";
  }

  static String largura(long valor) {
    return "long";
  }

  static String largura(Integer valor) {
    return "Integer";
  }

  static final class Ponto {
    private final int x;
    private final int y;

    Ponto(int x, int y) {
      this.x = x;
      this.y = y;
    }

    @Override
    public boolean equals(Object outro) {
      if (!(outro instanceof Ponto)) {
        return false;
      }
      Ponto ponto = (Ponto) outro;
      return x == ponto.x && y == ponto.y;
    }

    @Override
    public int hashCode() {
      return 31 * x + y;
    }
  }

  public static void main(String[] args) {
    Base base = new Derivada();
    System.out.println("ordem de inicializacao: " + String.join(", ", ORDEM));
    System.out.println("descreve no construtor da base: " + base.nomeNoConstrutor);
    System.out.println("descreve depois de construido: " + base.descreve());
    System.out.println("super em metodo sobrescrito: " + base.quem());
    System.out.println("campo pelo tipo Base: " + base.campo);
    System.out.println("campo pelo tipo Derivada: " + ((Derivada) base).campo);
    System.out.println("metodos estaticos: " + Base.estatico() + ", " + Derivada.estatico());
    System.out.println("nome da classe: " + base.getClass().getName());
    System.out.println("superclasse: " + base.getClass().getSuperclass().getName());
    System.out.println("instanceof Base: " + (base instanceof Base));

    Pessoa pessoa = new Pessoa();
    System.out.println("metodo default: " + pessoa.ola());
    System.out.println("metodo estatico de interface: " + Saudacao.estatica());
    System.out.println("instanceof Saudacao: " + (pessoa instanceof Saudacao));

    StringBuilder formas = new StringBuilder();
    for (Forma forma : new Forma[] {new Retangulo(2, 3), new Quadrado(4)}) {
      formas.append(formas.length() == 0 ? "" : " ").append(forma.resumo());
    }
    System.out.println("despacho abstrato: " + formas);

    StringBuilder operacoes = new StringBuilder();
    for (Operacao operacao : Operacao.values()) {
      operacoes.append(operacoes.length() == 0 ? "" : " ")
          .append(operacao.name())
          .append('#')
          .append(operacao.ordinal())
          .append('=')
          .append(operacao.aplica(6, 7));
    }
    System.out.println("enum com corpo por constante: " + operacoes);
    System.out.println("enum valueOf: " + (Operacao.valueOf("PRODUTO") == Operacao.PRODUTO));
    System.out.println(
        "classe declarante da constante: " + Operacao.SOMA.getDeclaringClass().getSimpleName());

    Caixa<String> caixa = new CaixaDeTexto("abc");
    System.out.println("metodo ponte de generico: " + caixa.pega());

    ClassesEHeranca externa = new ClassesEHeranca();
    System.out.println("classe interna: " + externa.new Interna().le());

    final int base10 = 10;
    Supplier<String> anonima = new Supplier<String>() {
      @Override
      public String get() {
        return "anonima captura " + base10;
      }
    };
    System.out.println("classe anonima: " + anonima.get());
    IntBinaryOperator lambda = (a, b) -> a * base10 + b;
    System.out.println("lambda: " + lambda.applyAsInt(4, 2));
    IntBinaryOperator referencia = Math::max;
    System.out.println("referencia de metodo: " + referencia.applyAsInt(-3, 8));

    Object texto = "x";
    System.out.println(
        "sobrecarga pelo tipo estatico: " + sobrecarga(texto) + " " + sobrecarga("x"));
    System.out.println("alargamento antes de boxing: " + largura(1));

    System.out.println("equals e hashCode: " + new Ponto(1, 2).equals(new Ponto(1, 2)) + " "
        + new Ponto(1, 2).hashCode());
    System.out.println("MARCADOR d0 classes-e-heranca");
  }
}
