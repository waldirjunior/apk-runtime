// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package d05;

import android.system.ErrnoException;
import android.system.Os;
import android.system.OsConstants;
import java.io.File;
import java.io.FileDescriptor;
import java.io.RandomAccessFile;
import java.lang.reflect.Method;

/** Os.mmap, Os.madvise e Os.msync com os números do Android. */
public final class MemoriaMapeada {
  private static final int MADV_DONTNEED = 4;
  private static final int MADV_FREE = 8;
  private static final int PROTECAO = OsConstants.PROT_READ | OsConstants.PROT_WRITE;

  private MemoriaMapeada() {}

  public static void main(String[] args) throws Exception {
    long pagina = Os.sysconf(OsConstants._SC_PAGESIZE);
    Class<?> memoria = Class.forName("libcore.io.Memory");
    Method gravar = memoria.getMethod("pokeByte", long.class, byte.class);
    Method ler = memoria.getMethod("peekByte", long.class);
    Method aconselhar = Os.class.getMethod("madvise", long.class, long.class, int.class);

    int anonimo = OsConstants.MAP_PRIVATE | OsConstants.MAP_ANONYMOUS;
    long inicio = Os.mmap(0, 3 * pagina, PROTECAO, anonimo, new FileDescriptor(), 0);
    for (long i = 0; i < 3 * pagina; i++) gravar.invoke(null, inicio + i, (byte) 0x5a);
    aconselhar.invoke(null, inicio + pagina, pagina, MADV_DONTNEED);
    StringBuilder paginas = new StringBuilder();
    for (int p = 0; p < 3; p++) {
      int sujos = 0;
      for (long i = 0; i < pagina; i++) {
        if ((byte) ler.invoke(null, inicio + p * pagina + i) != 0)
          sujos++;
      }
      paginas.append(sujos == 0 ? " zerada" : sujos == pagina ? " intacta" : " misturada");
    }
    aconselhar.invoke(null, inicio, pagina, MADV_FREE);
    System.out.println("madvise:" + paginas);

    try (RandomAccessFile arquivo = new RandomAccessFile(new File(args[0], "mapa"), "rw")) {
      arquivo.setLength(pagina);
      long mapa = Os.mmap(0, pagina, PROTECAO, OsConstants.MAP_SHARED, arquivo.getFD(), 0);
      gravar.invoke(null, mapa, (byte) 0x41);
      Os.msync(mapa, pagina, OsConstants.MS_SYNC);
      System.out.println("msync: " + (char) arquivo.read() + (char) (byte) ler.invoke(null, mapa));
      Os.munmap(mapa, pagina);
    } catch (ErrnoException e) {
      System.out.println("msync: " + e);
    }
  }
}
