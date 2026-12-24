// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.io.RandomAccessFile;
import java.io.Writer;
import java.nio.ByteBuffer;
import java.nio.MappedByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;
import java.util.List;

/**
 * Arquivos: java.io, acesso aleatório, canais com mapeamento em memória e java.nio.file. Recebe
 * uma pasta existente e vazia, trabalha numa subpasta e a apaga no fim.
 */
public final class Arquivos {
  private Arquivos() {}

  static String le(File arquivo) throws IOException {
    StringBuilder texto = new StringBuilder();
    try (BufferedReader leitor = new BufferedReader(
             new InputStreamReader(new FileInputStream(arquivo), StandardCharsets.UTF_8))) {
      String linha;
      while ((linha = leitor.readLine()) != null) {
        texto.append(texto.length() == 0 ? "" : "/").append(linha);
      }
    }
    return texto.toString();
  }

  static void escreve(File arquivo, String conteudo, boolean acrescenta) throws IOException {
    try (Writer escritor = new OutputStreamWriter(
             new FileOutputStream(arquivo, acrescenta), StandardCharsets.UTF_8)) {
      escritor.write(conteudo);
    }
  }

  public static void main(String[] args) throws IOException {
    if (args.length != 1) {
      throw new IllegalArgumentException("uso: Arquivos <pasta existente e vazia>");
    }
    File pasta = new File(args[0], "arquivos-d0");
    System.out.println("mkdir: " + pasta.mkdir() + " de novo=" + pasta.mkdir()
        + " isDirectory=" + pasta.isDirectory());

    File texto = new File(pasta, "texto.txt");
    escreve(texto, "linha 1\nlinha 2\n", false);
    System.out.println("escrita: " + texto.exists() + " " + texto.length() + " bytes");
    escreve(texto, "linha 3 com ç\n", true);
    System.out.println("acrescimo: " + texto.length() + " bytes, conteudo=" + le(texto));

    try (RandomAccessFile aleatorio = new RandomAccessFile(texto, "rw")) {
      aleatorio.seek(6);
      char lido = (char) aleatorio.read();
      aleatorio.seek(0);
      aleatorio.write('L');
      aleatorio.setLength(7);
      System.out.println("RandomAccessFile: lido=" + lido
          + " ponteiro=" + aleatorio.getFilePointer() + " tamanho=" + aleatorio.length());
    }
    System.out.println("depois do acesso aleatorio: " + le(texto));

    File renomeado = new File(pasta, "renomeado.txt");
    System.out.println("renameTo: " + texto.renameTo(renomeado) + " origem existe=" + texto.exists()
        + " destino existe=" + renomeado.exists());

    for (String nome : new String[] {"c.bin", "a.bin", "b.bin"}) {
      escreve(new File(pasta, nome), nome, false);
    }
    String[] nomes = pasta.list();
    Arrays.sort(nomes);
    System.out.println("listagem: " + Arrays.toString(nomes));

    File binario = new File(pasta, "canal.bin");
    try (FileChannel canal = FileChannel.open(binario.toPath(), StandardOpenOption.CREATE_NEW,
             StandardOpenOption.READ, StandardOpenOption.WRITE)) {
      ByteBuffer buffer = ByteBuffer.allocate(4096);
      for (int i = 0; i < 1024; i++) {
        buffer.putInt(i * i);
      }
      buffer.flip();
      while (buffer.hasRemaining()) {
        canal.write(buffer);
      }
      System.out.println("FileChannel: tamanho=" + canal.size() + " posicao=" + canal.position());
      MappedByteBuffer mapa = canal.map(FileChannel.MapMode.READ_WRITE, 0, canal.size());
      int valor = mapa.getInt(4 * 1000);
      mapa.putInt(0, 0x7f7f7f7f);
      mapa.force();
      ByteBuffer primeiro = ByteBuffer.allocate(4);
      canal.read(primeiro, 0);
      primeiro.flip();
      System.out.println("mmap: valor[1000]=" + valor
          + " escrita visivel=" + Integer.toHexString(primeiro.getInt()));
    }

    File naoExiste = new File(pasta, "nao-existe.txt");
    try (FileInputStream entrada = new FileInputStream(naoExiste)) {
      System.out.println("abriu arquivo inexistente: " + entrada.available());
    } catch (FileNotFoundException e) {
      System.out.println("arquivo inexistente: " + e.getClass().getName());
    }

    Path caminho = pasta.toPath().resolve("nio.txt");
    Files.write(caminho, Arrays.asList("primeira", "segunda"), StandardCharsets.UTF_8);
    List<String> linhas = Files.readAllLines(caminho, StandardCharsets.UTF_8);
    System.out.println("java.nio.file: " + linhas + " tamanho=" + Files.size(caminho)
        + " regular=" + Files.isRegularFile(caminho));
    try {
      Files.delete(pasta.toPath().resolve("nao-existe.txt"));
    } catch (NoSuchFileException e) {
      System.out.println("apagar inexistente: " + e.getClass().getName());
    }

    File datado = new File(pasta, "a.bin");
    System.out.println("lastModified: " + datado.setLastModified(1_000_000_000_000L) + " "
        + datado.lastModified());
    System.out.println("apagar pasta cheia: " + pasta.delete());

    String[] restantes = pasta.list();
    Arrays.sort(restantes);
    boolean apagou = true;
    for (String nome : restantes) {
      apagou &= new File(pasta, nome).delete();
    }
    System.out.println(
        "apagar arquivos: " + apagou + " pasta=" + pasta.delete() + " existe=" + pasta.exists());
    System.out.println("MARCADOR d0 arquivos");
  }
}
