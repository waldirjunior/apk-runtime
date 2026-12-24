// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package j;

import java.io.RandomAccessFile;
import java.nio.MappedByteBuffer;
import java.nio.channels.FileChannel;

/** Lê um arquivo mapeado que encolheu, o que o sistema recusa com SIGBUS e o ART não trata. */
public final class ArquivoEncolhido {
  private ArquivoEncolhido() {}

  public static void main(String[] args) throws Exception {
    int tamanho = 1 << 16;
    try (RandomAccessFile arquivo = new RandomAccessFile("/data/local/tmp/encolhe", "rw")) {
      arquivo.setLength(tamanho);
      MappedByteBuffer mapa = arquivo.getChannel().map(FileChannel.MapMode.READ_ONLY, 0, tamanho);
      System.out.println("antes: " + mapa.get(tamanho - 1));
      arquivo.setLength(0);
      System.out.println("depois: " + mapa.get(tamanho - 1));
    }
  }
}
