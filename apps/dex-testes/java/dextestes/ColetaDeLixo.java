// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.lang.ref.SoftReference;
import java.util.ArrayList;
import java.util.List;

/**
 * Coleta de lixo sob pressão: alocação contínua muito acima do que fica vivo, estruturas ligadas
 * descartadas em ciclo, um vetor grande e o esgotamento do heap. A especificação de SoftReference
 * garante que referências suaves a objetos só suavemente alcançáveis são limpas antes de a VM
 * lançar OutOfMemoryError; nada aqui depende de quando a coleta acontece.
 */
public final class ColetaDeLixo {
  private static final int BLOCO = 16 * 1024;
  private static final int JANELA = 1024;
  private static final long TOTAL_ALOCADO = 512L * 1024 * 1024;

  private ColetaDeLixo() {}

  static final class No {
    final No esquerda;
    final No direita;

    No(No esquerda, No direita) {
      this.esquerda = esquerda;
      this.direita = direita;
    }

    int conta() {
      return 1 + (esquerda == null ? 0 : esquerda.conta())
          + (direita == null ? 0 : direita.conta());
    }
  }

  static No arvore(int profundidade) {
    return profundidade == 0 ? new No(null, null)
                             : new No(arvore(profundidade - 1), arvore(profundidade - 1));
  }

  public static void main(String[] args) {
    byte[][] janela = new byte[JANELA][];
    long soma = 0;
    long blocos = TOTAL_ALOCADO / BLOCO;
    for (long i = 0; i < blocos; i++) {
      byte[] bloco = new byte[BLOCO];
      bloco[(int) (i % BLOCO)] = (byte) i;
      janela[(int) (i % JANELA)] = bloco;
      soma += bloco.length;
    }
    System.out.println("bytes alocados em blocos: " + soma);

    No viva = arvore(10);
    long nos = 0;
    for (int ciclo = 0; ciclo < 40; ciclo++) {
      nos += arvore(16).conta();
    }
    System.out.println("nos alocados em arvores descartadas: " + nos);
    System.out.println("arvore mantida viva: " + viva.conta());

    long[] grande = new long[16 * 1024 * 1024];
    grande[grande.length - 1] = 7;
    System.out.println("vetor grande: " + grande.length + " ultimo=" + grande[grande.length - 1]);
    grande = null;

    SoftReference<byte[]> suave = new SoftReference<>(new byte[8 * 1024 * 1024]);
    List<long[]> retidos = new ArrayList<>();
    boolean esgotou = false;
    try {
      while (true) {
        retidos.add(new long[128 * 1024]);
      }
    } catch (OutOfMemoryError e) {
      esgotou = true;
    }
    int quantos = retidos.size();
    retidos = null;
    System.out.println("heap esgotado e recuperado: " + esgotou + " " + (quantos > 0));
    System.out.println(
        "referencia suave limpa antes do OutOfMemoryError: " + (suave.get() == null));

    System.gc();
    byte[] depois = new byte[BLOCO];
    System.out.println("alocacao depois do esgotamento: " + depois.length);
    System.out.println("MARCADOR d0 coleta-de-lixo");
  }
}
