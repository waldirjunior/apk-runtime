// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyFactory;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.cert.Certificate;
import java.security.cert.CertificateFactory;
import java.security.spec.PKCS8EncodedKeySpec;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;

/**
 * O servidor de teste da rede do Degrau 6, só neste computador: HTTP com um texto em /ola e
 * WebSocket que devolve o que recebe em /eco, em texto claro e com TLS, um certificado por porta, e
 * as portas que não atendem. Roda pelo fonte, com o java 17:
 *
 * <pre>java Servidor.java PASTA</pre>
 *
 * PASTA tem um NOME.pem (a cadeia) e um NOME.chave.pem (PKCS #8, de curva elíptica) para cada porta
 * com TLS. Imprime uma linha NOME=PORTA para cada uma e termina quando a entrada padrão fecha, para
 * não sobreviver a quem o abriu.
 */
public final class Servidor {
  private static final String SEGREDO_DO_WEBSOCKET = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
  private static final int CONTINUACAO = 0;
  private static final int FIM = 8;
  private static final int PING = 9;
  private static final int PONG = 10;
  private static final InetAddress AQUI = InetAddress.getLoopbackAddress();
  /**
   * O que enche ou segura uma porta, até o fim do processo: solto, o coletor de lixo o fecharia.
   */
  private static final List<Closeable> PRESOS = new ArrayList<>();

  private Servidor() {}

  public static void main(String[] argumentos) throws Exception {
    Map<String, Integer> portas = new HashMap<>();
    portas.put("claro", atender(new ServerSocket(0, 50, AQUI)));
    try (var pasta = Files.newDirectoryStream(Path.of(argumentos[0]), "*.chave.pem")) {
      for (Path chave : pasta) {
        String nome = chave.getFileName().toString().replace(".chave.pem", "");
        Path cadeia = chave.resolveSibling(nome + ".pem");
        portas.put(nome,
            atender(
                contexto(cadeia, chave).getServerSocketFactory().createServerSocket(0, 50, AQUI)));
      }
    }
    portas.put("muda", segurar());
    portas.put("cheia", encher());
    portas.put("fechada", fechada());
    portas.forEach((nome, porta) -> System.out.println(nome + "=" + porta));
    System.out.println("pronto=sim");
    System.out.flush();
    while (System.in.read() >= 0) {
      // Só o fim da entrada interessa.
    }
    System.exit(0);
  }

  private static SSLContext contexto(Path cadeia, Path chave) throws Exception {
    Certificate[] certificados;
    try (var entrada = Files.newInputStream(cadeia)) {
      certificados = CertificateFactory.getInstance("X.509").generateCertificates(entrada).toArray(
          new Certificate[0]);
    }
    String pem = Files.readString(chave).replaceAll("-----[^-]+-----|\\s", "");
    PrivateKey privada = KeyFactory.getInstance("EC").generatePrivate(
        new PKCS8EncodedKeySpec(Base64.getDecoder().decode(pem)));
    KeyStore chaves = KeyStore.getInstance("PKCS12");
    chaves.load(null, null);
    chaves.setKeyEntry("servidor", privada, new char[0], certificados);
    KeyManagerFactory fabrica = KeyManagerFactory.getInstance("SunX509");
    fabrica.init(chaves, new char[0]);
    SSLContext contexto = SSLContext.getInstance("TLS");
    contexto.init(fabrica.getKeyManagers(), null, null);
    return contexto;
  }

  private static void prender(Closeable aberto) {
    synchronized (PRESOS) {
      PRESOS.add(aberto);
    }
  }

  private static void emSegundoPlano(Runnable tarefa) {
    Thread thread = new Thread(tarefa);
    thread.setDaemon(true);
    thread.start();
  }

  private static int atender(ServerSocket ouvinte) {
    emSegundoPlano(() -> {
      while (true) {
        try {
          Socket conexao = ouvinte.accept();
          emSegundoPlano(() -> conversar(conexao));
        } catch (IOException e) {
          throw new IllegalStateException(e);
        }
      }
    });
    return ouvinte.getLocalPort();
  }

  /** A porta que aceita a conexão e nunca responde. */
  private static int segurar() throws IOException {
    ServerSocket ouvinte = new ServerSocket(0, 50, AQUI);
    emSegundoPlano(() -> {
      while (true) {
        try {
          prender(ouvinte.accept());
        } catch (IOException e) {
          throw new IllegalStateException(e);
        }
      }
    });
    return ouvinte.getLocalPort();
  }

  /** A porta com a fila cheia: o kernel deixa a conexão seguinte sem resposta. */
  private static int encher() throws IOException {
    ServerSocket ouvinte = new ServerSocket(0, 1, AQUI);
    prender(ouvinte);
    while (true) {
      Socket conexao = new Socket();
      prender(conexao);
      try {
        conexao.connect(ouvinte.getLocalSocketAddress(), 300);
      } catch (SocketTimeoutException e) {
        return ouvinte.getLocalPort();
      }
    }
  }

  /**
   * A porta em que ninguém escuta. É uma que acabou de ser solta: o macOS não recusa a conexão a
   * uma que está presa sem escutar, só não responde.
   */
  private static int fechada() throws IOException {
    try (ServerSocket solta = new ServerSocket(0, 1, AQUI)) {
      return solta.getLocalPort();
    }
  }

  /**
   * Uma conexão, até o cliente fechar. Um que desiste no meio, como o que recusa o certificado, só
   * sai.
   */
  private static void conversar(Socket conexao) {
    try (conexao) {
      DataInputStream entrada =
          new DataInputStream(new BufferedInputStream(conexao.getInputStream()));
      OutputStream saida = conexao.getOutputStream();
      while (true) {
        String pedido = linha(entrada);
        if (pedido.isEmpty()) {
          return;
        }
        Map<String, String> cabecalhos = new HashMap<>();
        for (String linha = linha(entrada); !linha.isEmpty(); linha = linha(entrada)) {
          int separador = linha.indexOf(':');
          cabecalhos.put(linha.substring(0, separador).toLowerCase(Locale.ROOT),
              linha.substring(separador + 1).trim());
        }
        String caminho = pedido.split(" ")[1];
        if (caminho.equals("/eco")) {
          ecoar(entrada, saida, cabecalhos.get("sec-websocket-key"));
          return;
        }
        byte[] corpo = "olá".getBytes(StandardCharsets.UTF_8);
        String estado = caminho.equals("/ola") ? "200 OK" : "404 Not Found";
        saida.write(("HTTP/1.1 " + estado + "\r\nContent-Type: text/plain; charset=utf-8\r\n"
            + "Content-Length: " + corpo.length + "\r\n\r\n")
                .getBytes(StandardCharsets.US_ASCII));
        saida.write(corpo);
        saida.flush();
      }
    } catch (IOException e) {
      // O cliente foi embora.
    }
  }

  private static String linha(DataInputStream entrada) throws IOException {
    ByteArrayOutputStream linha = new ByteArrayOutputStream();
    for (int b = entrada.read(); b >= 0 && b != '\n'; b = entrada.read()) {
      if (b != '\r') {
        linha.write(b);
      }
    }
    return linha.toString(StandardCharsets.US_ASCII);
  }

  /** O WebSocket da RFC 6455: cada mensagem volta inteira, com o mesmo tipo, num quadro só. */
  private static void ecoar(DataInputStream entrada, OutputStream saida, String chave)
      throws IOException {
    saida.write(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n"
        + "Connection: Upgrade\r\nSec-WebSocket-Accept: " + aceite(chave) + "\r\n\r\n")
            .getBytes(StandardCharsets.US_ASCII));
    saida.flush();
    ByteArrayOutputStream mensagem = new ByteArrayOutputStream();
    int tipoDaMensagem = 0;
    while (true) {
      int primeiro = entrada.readUnsignedByte();
      int tipo = primeiro & 0x0f;
      boolean ultimo = (primeiro & 0x80) != 0;
      byte[] dados = quadro(entrada);
      if (tipo == FIM) {
        mandar(saida, FIM, dados);
        return;
      }
      if (tipo == PING) {
        mandar(saida, PONG, dados);
        continue;
      }
      if (tipo != CONTINUACAO) {
        tipoDaMensagem = tipo;
      }
      mensagem.write(dados);
      if (ultimo) {
        mandar(saida, tipoDaMensagem, mensagem.toByteArray());
        mensagem.reset();
      }
    }
  }

  private static String aceite(String chave) {
    try {
      return Base64.getEncoder().encodeToString(MessageDigest.getInstance("SHA-1").digest(
          (chave + SEGREDO_DO_WEBSOCKET).getBytes(StandardCharsets.US_ASCII)));
    } catch (java.security.NoSuchAlgorithmException e) {
      throw new IllegalStateException(e);
    }
  }

  private static byte[] quadro(DataInputStream entrada) throws IOException {
    long tamanho = entrada.readUnsignedByte() & 0x7f;
    if (tamanho == 126) {
      tamanho = entrada.readUnsignedShort();
    } else if (tamanho == 127) {
      tamanho = entrada.readLong();
    }
    byte[] mascara = entrada.readNBytes(4);
    byte[] dados = entrada.readNBytes(Math.toIntExact(tamanho));
    for (int i = 0; i < dados.length; i++) {
      dados[i] ^= mascara[i % 4];
    }
    return dados;
  }

  private static void mandar(OutputStream saida, int tipo, byte[] dados) throws IOException {
    ByteArrayOutputStream quadro = new ByteArrayOutputStream();
    quadro.write(0x80 | tipo);
    if (dados.length < 126) {
      quadro.write(dados.length);
    } else if (dados.length < 65536) {
      quadro.write(126);
      quadro.write(dados.length >> 8);
      quadro.write(dados.length);
    } else {
      quadro.write(127);
      for (int bits = 56; bits >= 0; bits -= 8) {
        quadro.write((int) ((long) dados.length >> bits));
      }
    }
    quadro.write(dados);
    saida.write(quadro.toByteArray());
    saida.flush();
  }
}
