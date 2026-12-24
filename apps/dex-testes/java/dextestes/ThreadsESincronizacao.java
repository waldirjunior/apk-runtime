// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.ReentrantLock;

/**
 * Threads e sincronização (JLS 17, java.util.concurrent): monitores, wait e notify, travas,
 * executores, interrupção e variáveis por thread. Toda saída é calculada depois de as threads
 * terminarem, para não depender do escalonamento.
 */
public final class ThreadsESincronizacao {
  private static final int THREADS = 4;
  private static final int INCREMENTOS = 100_000;

  private static int contadorComMonitor;

  private ThreadsESincronizacao() {}

  static synchronized void incrementa() {
    contadorComMonitor++;
  }

  static final class FilaLimitada {
    private final ArrayDeque<Integer> itens = new ArrayDeque<>();
    private final int capacidade;

    FilaLimitada(int capacidade) {
      this.capacidade = capacidade;
    }

    synchronized void poe(int item) throws InterruptedException {
      while (itens.size() == capacidade) {
        wait();
      }
      itens.addLast(item);
      notifyAll();
    }

    synchronized int tira() throws InterruptedException {
      while (itens.isEmpty()) {
        wait();
      }
      int item = itens.removeFirst();
      notifyAll();
      return item;
    }
  }

  static final class Revezamento {
    private final ReentrantLock trava = new ReentrantLock();
    private final Condition vez = trava.newCondition();
    private int proximo;
    private final StringBuilder sequencia = new StringBuilder();

    void executa(int quem, int rodadas, int participantes) throws InterruptedException {
      for (int i = 0; i < rodadas; i++) {
        trava.lock();
        try {
          while (proximo != quem) {
            vez.await();
          }
          sequencia.append(quem);
          proximo = (proximo + 1) % participantes;
          vez.signalAll();
        } finally {
          trava.unlock();
        }
      }
    }
  }

  static void juntaTodas(List<Thread> threads) throws InterruptedException {
    for (Thread thread : threads) {
      thread.start();
    }
    for (Thread thread : threads) {
      thread.join();
    }
  }

  public static void main(String[] args) throws InterruptedException, ExecutionException {
    List<Thread> threads = new ArrayList<>();
    for (int t = 0; t < THREADS; t++) {
      threads.add(new Thread(() -> {
        for (int i = 0; i < INCREMENTOS; i++) {
          incrementa();
        }
      }));
    }
    juntaTodas(threads);
    System.out.println("monitor: " + contadorComMonitor);

    Object trava = new Object();
    long[] somaComBloco = new long[1];
    threads.clear();
    for (int t = 0; t < THREADS; t++) {
      final int valor = t + 1;
      threads.add(new Thread(() -> {
        for (int i = 0; i < INCREMENTOS; i++) {
          synchronized (trava) {
            somaComBloco[0] += valor;
          }
        }
      }));
    }
    juntaTodas(threads);
    System.out.println("bloco synchronized: " + somaComBloco[0]);

    FilaLimitada fila = new FilaLimitada(2);
    long[] consumido = new long[1];
    Thread produtor = new Thread(() -> {
      try {
        for (int i = 1; i <= 1000; i++) {
          fila.poe(i);
        }
        fila.poe(-1);
      } catch (InterruptedException e) {
        Thread.currentThread().interrupt();
      }
    });
    Thread consumidor = new Thread(() -> {
      try {
        for (int item = fila.tira(); item != -1; item = fila.tira()) {
          consumido[0] += item;
        }
      } catch (InterruptedException e) {
        Thread.currentThread().interrupt();
      }
    });
    threads.clear();
    threads.add(produtor);
    threads.add(consumidor);
    juntaTodas(threads);
    System.out.println("wait e notify: " + consumido[0]);

    Revezamento revezamento = new Revezamento();
    threads.clear();
    for (int t = 0; t < 3; t++) {
      final int quem = t;
      threads.add(new Thread(() -> {
        try {
          revezamento.executa(quem, 4, 3);
        } catch (InterruptedException e) {
          Thread.currentThread().interrupt();
        }
      }));
    }
    juntaTodas(threads);
    System.out.println("ReentrantLock e Condition: " + revezamento.sequencia);

    ExecutorService executor = Executors.newFixedThreadPool(THREADS);
    AtomicInteger atomico = new AtomicInteger();
    List<Future<Integer>> futuros = new ArrayList<>();
    for (int tarefa = 1; tarefa <= 100; tarefa++) {
      final int valor = tarefa;
      futuros.add(executor.submit(() -> {
        atomico.incrementAndGet();
        return valor * valor;
      }));
    }
    long somaDosFuturos = 0;
    for (Future<Integer> futuro : futuros) {
      somaDosFuturos += futuro.get();
    }
    System.out.println("executor: soma=" + somaDosFuturos + " tarefas=" + atomico.get());

    CountDownLatch largada = new CountDownLatch(1);
    CountDownLatch chegada = new CountDownLatch(THREADS);
    ConcurrentHashMap<String, Integer> contagem = new ConcurrentHashMap<>();
    for (int t = 0; t < THREADS; t++) {
      executor.execute(() -> {
        try {
          largada.await();
          for (String palavra : "a b c a b a".split(" ")) {
            contagem.merge(palavra, 1, Integer::sum);
          }
        } catch (InterruptedException e) {
          Thread.currentThread().interrupt();
        } finally {
          chegada.countDown();
        }
      });
    }
    largada.countDown();
    System.out.println("CountDownLatch: " + chegada.await(60, TimeUnit.SECONDS));
    Map<String, Integer> ordenada = new TreeMap<>(contagem);
    System.out.println("ConcurrentHashMap: " + ordenada);
    executor.shutdown();
    System.out.println("executor encerrado: " + executor.awaitTermination(60, TimeUnit.SECONDS));

    AtomicReference<String> nomeVisto = new AtomicReference<>();
    Thread nomeada =
        new Thread(() -> nomeVisto.set(Thread.currentThread().getName()), "trabalhador-d0");
    System.out.println("estado antes de iniciar: " + nomeada.getState());
    nomeada.start();
    nomeada.join();
    System.out.println("nome dentro da thread: " + nomeVisto.get());
    System.out.println(
        "estado depois de terminar: " + nomeada.getState() + " viva=" + nomeada.isAlive());

    AtomicReference<String> interrupcao = new AtomicReference<>("nao interrompida");
    CountDownLatch dormindo = new CountDownLatch(1);
    Thread dorminhoca = new Thread(() -> {
      try {
        dormindo.countDown();
        Thread.sleep(600_000);
      } catch (InterruptedException e) {
        interrupcao.set("interrompida, flag=" + Thread.currentThread().isInterrupted());
      }
    });
    dorminhoca.start();
    dormindo.await();
    dorminhoca.interrupt();
    dorminhoca.join();
    System.out.println("interrupt em sleep: " + interrupcao.get());

    Object monitor = new Object();
    AtomicReference<String> esperaInterrompida = new AtomicReference<>();
    CountDownLatch esperando = new CountDownLatch(1);
    Thread esperadora = new Thread(() -> {
      synchronized (monitor) {
        esperando.countDown();
        try {
          while (true) {
            monitor.wait();
          }
        } catch (InterruptedException e) {
          esperaInterrompida.set("wait interrompido");
        }
      }
    });
    esperadora.start();
    esperando.await();
    synchronized (monitor) {
      esperadora.interrupt();
    }
    esperadora.join();
    System.out.println("interrupt em wait: " + esperaInterrompida.get());

    ThreadLocal<Integer> local = ThreadLocal.withInitial(() -> 0);
    int[] vistos = new int[THREADS];
    threads.clear();
    for (int t = 0; t < THREADS; t++) {
      final int indice = t;
      threads.add(new Thread(() -> {
        for (int i = 0; i <= indice; i++) {
          local.set(local.get() + 10);
        }
        vistos[indice] = local.get();
      }));
    }
    juntaTodas(threads);
    StringBuilder locais = new StringBuilder();
    for (int visto : vistos) {
      locais.append(locais.length() == 0 ? "" : ",").append(visto);
    }
    System.out.println("ThreadLocal: " + locais + " principal=" + local.get());

    AtomicReference<String> naoCapturada = new AtomicReference<>();
    Thread comFalha =
        new Thread(() -> { throw new IllegalStateException("falha na thread"); }, "com-falha");
    comFalha.setUncaughtExceptionHandler(
        (thread, erro) -> naoCapturada.set(thread.getName() + ": " + erro.getMessage()));
    comFalha.start();
    comFalha.join();
    System.out.println("excecao nao capturada: " + naoCapturada.get());

    Thread daemon = new Thread(() -> {});
    daemon.setDaemon(true);
    System.out.println(
        "daemon: " + daemon.isDaemon() + " principal daemon=" + Thread.currentThread().isDaemon());
    System.out.println("MARCADOR d0 threads-e-sincronizacao");
  }
}
