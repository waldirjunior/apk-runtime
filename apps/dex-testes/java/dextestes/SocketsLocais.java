// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.net.ConnectException;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Sockets locais em 127.0.0.1, sem resolução de nome: TCP com eco, várias conexões seguidas,
 * tempo limite de leitura, conexão recusada e UDP. Portas efêmeras não aparecem na saída.
 */
public final class SocketsLocais {
  private static final int CLIENTES = 3;

  private SocketsLocais() {}

  static InetAddress loopback() throws IOException {
    return InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
  }

  static void eco(ServerSocket servidor, AtomicReference<Throwable> erro) {
    try {
      for (int i = 0; i < CLIENTES; i++) {
        try (Socket conexao = servidor.accept();
            BufferedReader leitor = new BufferedReader(
                new InputStreamReader(conexao.getInputStream(), StandardCharsets.UTF_8));
            PrintWriter escritor = new PrintWriter(
                new OutputStreamWriter(conexao.getOutputStream(), StandardCharsets.UTF_8), true)) {
          for (String linha = leitor.readLine(); linha != null; linha = leitor.readLine()) {
            escritor.print(linha.toUpperCase(Locale.ROOT) + "\n");
            escritor.flush();
          }
        }
      }
    } catch (IOException e) {
      erro.set(e);
    }
  }

  public static void main(String[] args) throws Exception {
    InetAddress local = loopback();
    try (ServerSocket servidor = new ServerSocket(0, 50, local)) {
      System.out.println("ServerSocket: ligado=" + servidor.isBound()
          + " endereco=" + servidor.getInetAddress().getHostAddress()
          + " porta efemera=" + (servidor.getLocalPort() > 0));
      AtomicReference<Throwable> erro = new AtomicReference<>();
      Thread atendente = new Thread(() -> eco(servidor, erro), "eco");
      atendente.start();
      StringBuilder respostas = new StringBuilder();
      for (int i = 1; i <= CLIENTES; i++) {
        try (Socket cliente = new Socket(local, servidor.getLocalPort());
            BufferedReader leitor = new BufferedReader(
                new InputStreamReader(cliente.getInputStream(), StandardCharsets.UTF_8));
            PrintWriter escritor = new PrintWriter(
                new OutputStreamWriter(cliente.getOutputStream(), StandardCharsets.UTF_8))) {
          cliente.setTcpNoDelay(true);
          escritor.print("cliente " + i + " ação\nsegunda linha\n");
          escritor.flush();
          respostas.append(respostas.length() == 0 ? "" : " | ")
              .append(leitor.readLine())
              .append(" / ")
              .append(leitor.readLine());
          cliente.shutdownOutput();
          respostas.append(" / fim=").append(leitor.readLine() == null);
        }
      }
      atendente.join();
      System.out.println("eco TCP: " + respostas);
      System.out.println("erro no servidor: " + (erro.get() == null ? "nenhum" : erro.get()));
    }

    try (ServerSocket mudo = new ServerSocket(0, 1, local);
        Socket cliente = new Socket(local, mudo.getLocalPort()); Socket aceito = mudo.accept()) {
      cliente.setSoTimeout(200);
      InputStream entrada = cliente.getInputStream();
      try {
        System.out.println("leitura sem dados retornou: " + entrada.read());
      } catch (SocketTimeoutException e) {
        System.out.println("tempo limite de leitura: " + e.getClass().getName());
      }
      OutputStream saida = aceito.getOutputStream();
      saida.write(new byte[] {42, 43});
      saida.flush();
      System.out.println(
          "leitura depois do tempo limite: " + entrada.read() + " " + entrada.read());
      System.out.println("enderecos: local=" + cliente.getLocalAddress().getHostAddress()
          + " remoto="
          + ((InetSocketAddress) cliente.getRemoteSocketAddress()).getAddress().getHostAddress());
    }

    int portaFechada;
    try (ServerSocket temporario = new ServerSocket(0, 1, local)) {
      portaFechada = temporario.getLocalPort();
    }
    try (Socket recusado = new Socket(local, portaFechada)) {
      System.out.println("conectou em porta fechada: " + recusado.isConnected());
    } catch (ConnectException e) {
      System.out.println("conexao recusada: " + e.getClass().getName());
    }

    try (DatagramSocket receptor = new DatagramSocket(0, local);
        DatagramSocket emissor = new DatagramSocket(0, local)) {
      receptor.setSoTimeout(10_000);
      byte[] mensagem = "datagrama ç".getBytes(StandardCharsets.UTF_8);
      emissor.send(new DatagramPacket(mensagem, mensagem.length, local, receptor.getLocalPort()));
      DatagramPacket recebido = new DatagramPacket(new byte[64], 64);
      receptor.receive(recebido);
      System.out.println(
          "UDP: " + new String(recebido.getData(), 0, recebido.getLength(), StandardCharsets.UTF_8)
          + " " + recebido.getLength()
          + " bytes, do emissor=" + (recebido.getPort() == emissor.getLocalPort()));
    }
    System.out.println("MARCADOR d0 sockets-locais");
  }
}
