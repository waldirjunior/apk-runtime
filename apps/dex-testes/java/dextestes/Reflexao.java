// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Member;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * Reflexão (java.lang.reflect): busca de classe por nome, membros declarados, acesso a membro
 * privado, anotações em tempo de execução, proxy dinâmico e vetores. A ordem dos membros devolvidos
 * não é especificada; a saída ordena por nome.
 */
public final class Reflexao {
  private Reflexao() {}

  @Retention(RetentionPolicy.RUNTIME)
  @Target({ElementType.METHOD, ElementType.TYPE})
  @interface Marca {
    String valor();

    int numero() default 7;
  }

  interface Calculadora {
    int soma(int a, int b);

    String nome();
  }

  interface Nomeado {
    String nome();
  }

  @Marca(valor = "na classe")
  static class Alvo implements Calculadora, Nomeado {
    public static final String CONSTANTE = "constante";
    private int contador;
    protected List<String> itens = new ArrayList<>();
    String rotulo;

    public Alvo() {
      this("padrao", 0);
    }

    private Alvo(String rotulo, int contador) {
      this.rotulo = rotulo;
      this.contador = contador;
    }

    @Override
    public int soma(int a, int b) {
      return a + b;
    }

    @Override
    public String nome() {
      return "alvo " + rotulo;
    }

    @Marca(valor = "no metodo", numero = 3)
    private String segredo(String prefixo) {
      return prefixo + contador;
    }

    static synchronized String estatico(int vezes) {
      StringBuilder texto = new StringBuilder();
      for (int i = 0; i < vezes; i++) {
        texto.append('*');
      }
      return texto.toString();
    }

    void falha() {
      throw new IllegalStateException("falha refletida");
    }
  }

  enum Cor { VERMELHO, VERDE, AZUL }

  static String nomes(Member[] membros) {
    List<String> nomes = new ArrayList<>();
    for (Member membro : membros) {
      if (!membro.isSynthetic()) {
        nomes.add(membro.getName());
      }
    }
    Collections.sort(nomes);
    return String.join(",", nomes);
  }

  public static void main(String[] args) throws ReflectiveOperationException {
    Class<?> classe = Class.forName("dextestes.Reflexao$Alvo");
    System.out.println("forName: " + classe.getName() + " simples=" + classe.getSimpleName());
    System.out.println("campos declarados: " + nomes(classe.getDeclaredFields()));
    System.out.println("metodos declarados: " + nomes(classe.getDeclaredMethods()));
    System.out.println("construtores declarados: " + classe.getDeclaredConstructors().length);
    List<String> interfaces = new ArrayList<>();
    for (Class<?> interfaceDeclarada : classe.getInterfaces()) {
      interfaces.add(interfaceDeclarada.getSimpleName());
    }
    System.out.println("interfaces em ordem de declaracao: " + interfaces);
    System.out.println("superclasse: " + classe.getSuperclass().getName());
    System.out.println("atribuivel: " + Calculadora.class.isAssignableFrom(classe) + " "
        + classe.isAssignableFrom(Calculadora.class));

    Constructor<?> privado = classe.getDeclaredConstructor(String.class, int.class);
    System.out.println("modificadores do construtor: " + Modifier.toString(privado.getModifiers()));
    privado.setAccessible(true);
    Object alvo = privado.newInstance("refletido", 41);

    Field contador = classe.getDeclaredField("contador");
    contador.setAccessible(true);
    contador.setInt(alvo, contador.getInt(alvo) + 1);
    System.out.println("campo privado: " + contador.getInt(alvo) + " tipo=" + contador.getType());

    Method segredo = classe.getDeclaredMethod("segredo", String.class);
    segredo.setAccessible(true);
    System.out.println("metodo privado: " + segredo.invoke(alvo, "valor="));
    Marca marcaNoMetodo = segredo.getAnnotation(Marca.class);
    System.out.println(
        "anotacao no metodo: " + marcaNoMetodo.valor() + " " + marcaNoMetodo.numero());
    Marca marcaNaClasse = classe.getAnnotation(Marca.class);
    System.out.println(
        "anotacao na classe: " + marcaNaClasse.valor() + " " + marcaNaClasse.numero());

    Method estatico = classe.getDeclaredMethod("estatico", int.class);
    System.out.println("metodo estatico: " + estatico.invoke(null, 3)
        + " modificadores=" + Modifier.toString(estatico.getModifiers()));
    System.out.println("constante: " + classe.getField("CONSTANTE").get(null)
        + " modificadores=" + Modifier.toString(classe.getField("CONSTANTE").getModifiers()));

    Field itens = classe.getDeclaredField("itens");
    ParameterizedType tipoDeItens = (ParameterizedType) itens.getGenericType();
    System.out.println("tipo generico: " + tipoDeItens.getRawType().getTypeName() + " de "
        + tipoDeItens.getActualTypeArguments()[0].getTypeName());

    try {
      classe.getDeclaredMethod("falha").invoke(alvo);
    } catch (InvocationTargetException e) {
      System.out.println("excecao do metodo invocado: " + e.getCause().getClass().getName() + ": "
          + e.getCause().getMessage());
    }
    try {
      classe.getDeclaredMethod("inexistente");
    } catch (NoSuchMethodException e) {
      System.out.println("metodo inexistente: " + e.getClass().getName());
    }

    Calculadora real = (Calculadora) classe.getConstructor().newInstance();
    Calculadora proxy = (Calculadora) Proxy.newProxyInstance(Reflexao.class.getClassLoader(),
        new Class<?>[] {Calculadora.class, Nomeado.class}, (instancia, metodo, argumentos) -> {
          if (metodo.getName().equals("soma")) {
            return (Integer) metodo.invoke(real, argumentos) * 10;
          }
          return "proxy de " + metodo.invoke(real, argumentos);
        });
    System.out.println("proxy: " + proxy.soma(2, 3) + " " + proxy.nome());
    System.out.println("proxy implementa: " + (proxy instanceof Nomeado) + " "
        + Proxy.isProxyClass(proxy.getClass()));

    Object vetor = Array.newInstance(int.class, 3);
    for (int i = 0; i < Array.getLength(vetor); i++) {
      Array.setInt(vetor, i, (i + 1) * (i + 1));
    }
    System.out.println("vetor refletido: " + vetor.getClass().getName() + " "
        + Array.getInt(vetor, 2) + " componente=" + vetor.getClass().getComponentType());
    System.out.println("nome de vetor de objetos: " + String[][].class.getName());

    StringBuilder cores = new StringBuilder();
    for (Cor cor : Cor.class.getEnumConstants()) {
      cores.append(cores.length() == 0 ? "" : ",").append(cor);
    }
    System.out.println("constantes de enum: " + cores + " isEnum=" + Cor.class.isEnum());
    System.out.println("tipos primitivos: " + int.class.getName() + " " + int.class.isPrimitive()
        + " " + Integer.TYPE.equals(int.class));
    System.out.println("MARCADOR d0 reflexao");
  }
}
