// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package b1;

/**
 * Programa da meta B.1: com o framework no boot classpath, `android.app.ActivityThread` é carregada
 * pelo carregador de boot, e os tipos citados nas assinaturas de todos os membros dela resolvem.
 *
 * <p>A classe não é inicializada: o inicializador estático dela chega a métodos nativos do
 * framework, que são a meta B.2.
 */
public final class ResolverActivityThread {
  private static final String NOME = "android.app.ActivityThread";

  private ResolverActivityThread() {}

  public static void main(String[] args) throws ClassNotFoundException {
    Class<?> classe = Class.forName(NOME, false, null);
    if (classe.getClassLoader() != Object.class.getClassLoader()) {
      throw new IllegalStateException(NOME + " veio de " + classe.getClassLoader());
    }
    int membros = classe.getDeclaredMethods().length + classe.getDeclaredFields().length
        + classe.getDeclaredConstructors().length;
    if (membros == 0) {
      throw new IllegalStateException(NOME + " sem membros");
    }
    System.out.println(NOME + " resolvida no boot classpath");
  }
}
