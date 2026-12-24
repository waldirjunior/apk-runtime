// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.util.ArrayList;
import java.util.List;

/**
 * Exceções: try, catch e finally (JLS 14.20), try-with-resources com supressão (JLS 14.20.3),
 * exceções lançadas pela própria VM (JLS 15) e falha de inicialização de classe (JLS 12.4.2). Das
 * exceções da VM só se imprime a classe: a mensagem não é definida pela especificação.
 */
public final class Excecoes {
  private static final List<String> EVENTOS = new ArrayList<>();

  private Excecoes() {}

  static final class FalhaDeNegocio extends Exception {
    private static final long serialVersionUID = 1L;

    FalhaDeNegocio(String mensagem, Throwable causa) {
      super(mensagem, causa);
    }
  }

  static final class Recurso implements AutoCloseable {
    private final String nome;
    private final boolean falhaAoFechar;

    Recurso(String nome, boolean falhaAoFechar) {
      this.nome = nome;
      this.falhaAoFechar = falhaAoFechar;
      EVENTOS.add("abre " + nome);
    }

    @Override
    public void close() {
      EVENTOS.add("fecha " + nome);
      if (falhaAoFechar) {
        throw new IllegalStateException("falha ao fechar " + nome);
      }
    }
  }

  static final class InicializacaoQueFalha {
    static final int VALOR = calcula();

    private InicializacaoQueFalha() {}

    static int calcula() {
      throw new IllegalArgumentException("inicializacao estatica");
    }
  }

  static int retornoComFinally() {
    try {
      EVENTOS.add("try");
      return 1;
    } finally {
      EVENTOS.add("finally");
    }
  }

  static void nivel3() {
    try {
      throw new UnsupportedOperationException("nivel 3");
    } finally {
      EVENTOS.add("finally 3");
    }
  }

  static void nivel2() {
    try {
      nivel3();
    } finally {
      EVENTOS.add("finally 2");
    }
  }

  static void encadeada() throws FalhaDeNegocio {
    try {
      Integer.parseInt("nao numero");
    } catch (NumberFormatException e) {
      throw new FalhaDeNegocio("pedido invalido", e);
    }
  }

  static int recursao(int profundidade) {
    return recursao(profundidade + 1) + 1;
  }

  static String classeDe(Runnable acao) {
    try {
      acao.run();
      return "nenhuma";
    } catch (Throwable t) {
      return t.getClass().getName();
    }
  }

  static String eventos() {
    String texto = String.join(", ", EVENTOS);
    EVENTOS.clear();
    return texto;
  }

  public static void main(String[] args) {
    System.out.println("return com finally: " + retornoComFinally() + " [" + eventos() + "]");

    try {
      nivel2();
    } catch (UnsupportedOperationException e) {
      EVENTOS.add("capturada " + e.getMessage());
    }
    System.out.println("propagacao: " + eventos());

    try {
      encadeada();
    } catch (FalhaDeNegocio e) {
      System.out.println(
          "causa encadeada: " + e.getMessage() + " <- " + e.getCause().getClass().getName());
    }

    try (Recurso a = new Recurso("a", true); Recurso b = new Recurso("b", true)) {
      EVENTOS.add("corpo com " + a.nome + b.nome);
      throw new IllegalStateException("corpo");
    } catch (IllegalStateException e) {
      StringBuilder suprimidas = new StringBuilder();
      for (Throwable suprimida : e.getSuppressed()) {
        suprimidas.append(" | ").append(suprimida.getMessage());
      }
      System.out.println("try-with-resources: " + eventos());
      System.out.println("principal e suprimidas: " + e.getMessage() + suprimidas);
    }

    try {
      if (args.length == 0) {
        throw new IllegalArgumentException("multi");
      }
    } catch (IllegalArgumentException | IllegalStateException e) {
      System.out.println("multi-catch: " + e.getClass().getSimpleName());
    }

    int zero = args.length;
    int[] vetor = new int[2];
    Object[] textos = new String[1];
    Object numero = Integer.valueOf(1);
    String nulo = args.length > 0 ? args[0] : null;
    System.out.println("divisao inteira por zero: " + classeDe(() -> System.out.print(1 / zero)));
    System.out.println("divisao long por zero: " + classeDe(() -> System.out.print(1L / zero)));
    System.out.println("divisao double por zero: " + (1.0 / zero));
    System.out.println("indice fora do vetor: " + classeDe(() -> vetor[vetor.length] = 1));
    System.out.println("chamada em nulo: " + classeDe(() -> nulo.length()));
    System.out.println("conversao invalida: " + classeDe(() -> System.out.print((String) numero)));
    System.out.println("tamanho negativo: " + classeDe(() -> System.out.print(new int[zero - 1])));
    System.out.println("armazenamento invalido: " + classeDe(() -> textos[0] = numero));
    System.out.println("pilha estourada: " + classeDe(() -> recursao(0)));
    System.out.println("pilha depois do estouro: " + classeDe(() -> retornoComFinally()));
    EVENTOS.clear();
    System.out.println("inicializacao que falha: "
        + classeDe(() -> System.out.print(InicializacaoQueFalha.VALOR)));
    System.out.println(
        "segundo acesso: " + classeDe(() -> System.out.print(InicializacaoQueFalha.VALOR)));
    System.out.println("MARCADOR d0 excecoes");
  }
}
