// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package b1;

import java.io.BufferedReader;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

/**
 * Programa da meta B.1: carrega pelo carregador de boot, sem inicializar, cada classe da lista
 * (uma por linha, em nome interno) e resolve os tipos das assinaturas dos membros dela. Imprime uma
 * linha por classe que falha, com a exceção, e no fim quantas carregaram.
 */
public final class CarregarClasses {
  private CarregarClasses() {}

  public static void main(String[] args) throws IOException {
    int carregadas = 0;
    try (BufferedReader lista = new BufferedReader(
             new InputStreamReader(new FileInputStream(args[0]), StandardCharsets.UTF_8))) {
      String nome;
      while ((nome = lista.readLine()) != null) {
        try {
          Class<?> classe = Class.forName(nome.replace('/', '.'), false, null);
          classe.getDeclaredMethods();
          classe.getDeclaredFields();
          classe.getDeclaredConstructors();
          carregadas++;
        } catch (ClassNotFoundException | LinkageError e) {
          System.out.println("falha " + nome + " " + e.getClass().getName());
        }
      }
    }
    System.out.println("carregadas " + carregadas);
  }
}
