// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package j;

import java.util.concurrent.atomic.AtomicReference;

/**
 * Escreve referências por cada caminho do interpretador com o coletor rodando sem parar, e confere
 * o conteúdo depois.
 *
 * <p>Os donos sobrevivem a uma coleta antes da primeira escrita, e cada valor novo só é alcançável
 * pelo dono. A coleta parcial só olha os objetos novos e os donos antigos com o cartão marcado: uma
 * escrita que não marca o cartão certo deixa o valor ser liberado, e a memória dele volta para
 * outra thread, que a preenche com outro conteúdo.
 *
 * <p>Um cartão cobre 1 KB. Para um caminho não esconder a falta de outro, cada etapa escreve por um
 * só, e as matrizes têm um tamanho que mais nenhum objeto do programa tem: o alocador põe cada
 * tamanho em páginas próprias.
 */
public final class EscritasComColeta {
  private static final int DONOS = 200;
  private static final int NA_MATRIZ = 61;
  private static final int LIXO_POR_ETAPA = 6_000;

  private static final int CAMPO = 0;
  private static final int CAMPO_VOLATIL = 1;
  private static final int MATRIZ_DO_TIPO = 2;
  private static final int MATRIZ_COM_SUBTIPO = 3;
  private static final int MATRIZ_DE_OBJETOS = 4;
  private static final int MATRIZ_DE_INTERFACE = 5;
  private static final int MATRIZ_PREENCHIDA = 6;
  private static final int REFERENCIA_ATOMICA = 7;
  private static final int ESTATICO = 8;
  private static final int ESTATICO_VOLATIL = 9;
  private static final int CAMINHOS = 10;

  /** Um valor que diz se ainda é ele mesmo. */
  static class No implements Comparable<No> {
    final int numero;
    final long sinal;
    final No par;
    final int[] corpo;

    No(int numero, No par) {
      this.numero = numero;
      this.sinal = sinal(numero);
      this.par = par;
      this.corpo = new int[] {numero, ~numero, numero * 31};
    }

    static long sinal(int numero) {
      return (numero * 0x9E3779B97F4A7C15L) ^ 0x5bd1e995L;
    }

    boolean inteiro(int esperado) {
      return numero == esperado && sinal == sinal(esperado) && corpo.length == 3
          && corpo[0] == esperado && corpo[1] == ~esperado && corpo[2] == esperado * 31
          && (par == null || par.inteiro(-esperado));
    }

    @Override
    public int compareTo(No outro) {
      return Integer.compare(numero, outro.numero);
    }
  }

  /** O valor de tipo diferente do componente da matriz, que passa pela verificação de tipo. */
  static final class NoFilho extends No {
    NoFilho(int numero, No par) {
      super(numero, par);
    }
  }

  static final class Dono {
    No campo;
    volatile No volatil;
    No[] preenchida;
    long a;
    long b;
    long c;
    long d;
    final No[] matriz = new No[NA_MATRIZ];
    final Object[] objetos = new Object[NA_MATRIZ];
    final Comparable<?>[] comparaveis = new Comparable<?>[NA_MATRIZ];
    final AtomicReference<No> atomica = new AtomicReference<>();
  }

  static No estatico;
  static volatile No estaticoVolatil;

  private EscritasComColeta() {}

  static No novo(int numero) {
    return new No(numero, new No(-numero, null));
  }

  static int numero(int etapa, int dono) {
    return etapa * DONOS + dono + 1;
  }

  static void escrever(Dono dono, int caminho, int numero) {
    int lugar = numero % NA_MATRIZ;
    switch (caminho) {
      case CAMPO:
        dono.campo = novo(numero);
        break;
      case CAMPO_VOLATIL:
        dono.volatil = novo(numero);
        break;
      case MATRIZ_DO_TIPO:
        dono.matriz[lugar] = novo(numero);
        break;
      case MATRIZ_COM_SUBTIPO:
        dono.matriz[lugar] = new NoFilho(numero, new No(-numero, null));
        break;
      case MATRIZ_DE_OBJETOS:
        dono.objetos[lugar] = novo(numero);
        break;
      case MATRIZ_DE_INTERFACE:
        dono.comparaveis[lugar] = novo(numero);
        break;
      case MATRIZ_PREENCHIDA:
        dono.preenchida = new No[] {novo(numero), novo(numero)};
        break;
      case REFERENCIA_ATOMICA:
        dono.atomica.set(novo(numero));
        break;
      case ESTATICO:
        estatico = novo(numero);
        break;
      case ESTATICO_VOLATIL:
        estaticoVolatil = novo(numero);
        break;
      default:
        throw new AssertionError(caminho);
    }
  }

  static Object ler(Dono dono, int caminho, int numero) {
    int lugar = numero % NA_MATRIZ;
    switch (caminho) {
      case CAMPO:
        return dono.campo;
      case CAMPO_VOLATIL:
        return dono.volatil;
      case MATRIZ_DO_TIPO:
      case MATRIZ_COM_SUBTIPO:
        return dono.matriz[lugar];
      case MATRIZ_DE_OBJETOS:
        return dono.objetos[lugar];
      case MATRIZ_DE_INTERFACE:
        return dono.comparaveis[lugar];
      case MATRIZ_PREENCHIDA:
        return dono.preenchida[numero & 1];
      case REFERENCIA_ATOMICA:
        return dono.atomica.get();
      case ESTATICO:
        return estatico;
      case ESTATICO_VOLATIL:
        return estaticoVolatil;
      default:
        throw new AssertionError(caminho);
    }
  }

  static int conferir(Dono dono, int caminho, int numero) {
    Object valor = ler(dono, caminho, numero);
    if (valor instanceof No && ((No) valor).inteiro(numero))
      return 0;
    System.out.println("estragado: caminho " + caminho + ", valor " + numero);
    return 1;
  }

  /** Os valores ficam só nos registradores de cada chamada, com uma coleta provável no meio. */
  static int pelosRegistradores(int fundo, No a, Object b, long c, No[] d) {
    No daqui = novo(fundo + 1);
    int erros =
        fundo == 0 ? 0 : pelosRegistradores(fundo - 1, daqui, a, c + 1, new No[] {daqui, a});
    erros += daqui.inteiro(fundo + 1) ? 0 : 1;
    erros += a.inteiro(fundo + 2) ? 0 : 1;
    erros += d[0] == a ? 0 : 1;
    erros += b != null ? 0 : 1;
    return erros;
  }

  /** Ocupa a memória liberada com objetos do mesmo tamanho, e provoca as coletas. */
  static final class Lixo extends Thread {
    volatile boolean fim;
    volatile long feitos;

    @Override
    public void run() {
      No[] ultimos = new No[1024];
      for (int i = 0; !fim; i++) {
        ultimos[i & 1023] = novo(0x40000000 | (i & 0xffffff));
        feitos++;
      }
    }
  }

  public static void main(String[] args) throws Exception {
    int voltas = Integer.parseInt(args[0]);
    Dono[] donos = new Dono[DONOS];
    for (int i = 0; i < DONOS; i++) donos[i] = new Dono();
    System.gc();

    Lixo lixo = new Lixo();
    lixo.start();
    int estragados = 0;
    for (int etapa = 0; etapa < voltas * CAMINHOS; etapa++) {
      int caminho = etapa % CAMINHOS;
      int quantos = caminho >= ESTATICO ? 1 : DONOS;
      for (int i = 0; i < quantos; i++) escrever(donos[i], caminho, numero(etapa, i));
      long antes = lixo.feitos;
      if (caminho == 0) {
        No base = novo(62);
        estragados += pelosRegistradores(60, base, base, 7L, new No[] {base});
      }
      while (lixo.feitos - antes < LIXO_POR_ETAPA && lixo.isAlive()) Thread.yield();
      if (!lixo.isAlive())
        throw new IllegalStateException("a thread do lixo caiu");
      for (int i = 0; i < quantos; i++) {
        estragados += conferir(donos[i], caminho, numero(etapa, i));
      }
    }
    lixo.fim = true;
    lixo.join();
    System.out.println("voltas: " + voltas + ", estragados: " + estragados);
    System.exit(estragados == 0 ? 0 : 1);
  }
}
