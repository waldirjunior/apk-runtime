// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package dextestes;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.PriorityQueue;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.IntStream;

/**
 * Strings, números e coleções. Só aparece na saída o que a especificação fixa: hashCode de String,
 * formatação com Locale.ROOT, ordem de coleções ordenadas ou de inserção. Conjuntos e mapas por
 * hash são impressos depois de ordenados.
 */
public final class StringsEColecoes {
  private StringsEColecoes() {}

  public static void main(String[] args) {
    String texto = "apk-runtime";
    System.out.println("hashCode: " + texto.hashCode() + " vazio="
        + "".hashCode());
    System.out.println("substring e indexOf: " + texto.substring(4) + " " + texto.indexOf('-') + " "
        + texto.lastIndexOf("t") + " " + texto.contains("run"));
    System.out.println("replace e maiusculas: " + texto.replace('-', '_').toUpperCase(Locale.ROOT));
    System.out.println("split: " + Arrays.toString("a,b,,c,,".split(",")));
    System.out.println("split com limite: " + Arrays.toString("a,b,,c,,".split(",", -1)));
    System.out.println("join e repeat: " + String.join("|", "x", "y", "z") + " "
        + "ab".repeat(3));
    System.out.println("trim e strip: ["
        + "  meio \t".trim() + "] ["
        + "\u2003meio\u2003".strip() + "]");
    System.out.println("compareTo: "
        + "abc".compareTo("abd") + " "
        + "b".compareTo("a") + " "
        + "Abc".equalsIgnoreCase("aBC"));
    System.out.println("intern: " + (new String("chave").intern() == "chave"));

    String acentuado = "ação";
    byte[] utf8 = acentuado.getBytes(StandardCharsets.UTF_8);
    System.out.println("UTF-8: " + acentuado.length() + " caracteres, " + utf8.length
        + " bytes, ida e volta=" + new String(utf8, StandardCharsets.UTF_8).equals(acentuado));
    System.out.println(
        "ISO-8859-1: " + acentuado.getBytes(StandardCharsets.ISO_8859_1).length + " bytes");
    String emoji = "a\uD83D\uDE00b";
    System.out.println("pontos de codigo: length=" + emoji.length()
        + " codePoints=" + emoji.codePointCount(0, emoji.length()) + " U+"
        + Integer.toHexString(emoji.codePointAt(1)).toUpperCase(Locale.ROOT));
    System.out.println("maiusculas especiais: "
        + "straße".toUpperCase(Locale.ROOT));
    System.out.println("Character: " + Character.isLetter('ç') + " " + Character.isDigit('7') + " "
        + Character.toChars(0x1F600).length);

    StringBuilder construtor = new StringBuilder("0123456789");
    construtor.reverse().insert(0, '[').append(']').deleteCharAt(5).setCharAt(1, 'X');
    System.out.println("StringBuilder: " + construtor);

    System.out.println("format: "
        + String.format(
            Locale.ROOT, "%05d|%-6s|%x|%.3f|%,d|%e", 42, "ab", 255, Math.PI, 1234567, 12345.678));
    System.out.println("inteiros: " + Integer.parseInt("-123") + " " + Integer.toHexString(-1) + " "
        + Integer.toBinaryString(10) + " " + (Integer.MAX_VALUE + 1) + " " + Long.MIN_VALUE);
    System.out.println("divisao e resto: " + (-7 / 2) + " " + (-7 % 3) + " " + Math.floorMod(-7, 3)
        + " " + Math.floorDiv(-7, 2));
    System.out.println(
        "deslocamentos: " + (-16 >> 2) + " " + (-16 >>> 28) + " " + (1 << 33) + " " + (1L << 33));
    System.out.println(
        "double: " + (0.1 + 0.2) + " " + 100.0 + " " + 1.0e10 + " " + 1.0e-5 + " " + (float) 0.1);
    System.out.println("conversoes: " + (int) 3.99 + " " + (int) -3.99 + " " + (int) Double.NaN
        + " " + (int) 1e20 + " " + (long) Float.POSITIVE_INFINITY + " " + (byte) 200 + " "
        + (char) 65);
    System.out.println("especiais: " + (0.0 / 0.0) + " " + (-1.0 / 0.0) + " "
        + Double.compare(0.0, -0.0) + " " + (0.0 == -0.0) + " " + Math.sqrt(-1));
    System.out.println("Math: " + Math.abs(Integer.MIN_VALUE) + " " + Math.round(2.5) + " "
        + Math.round(-2.5) + " " + Math.max(3, 9) + " " + Math.pow(2, 10) + " "
        + StrictMath.floor(-1.5));
    System.out.println("BigInteger: " + fatorial(30) + " "
        + BigInteger.valueOf(2).pow(100).mod(BigInteger.valueOf(97)));
    System.out.println("BigDecimal: " + new BigDecimal("1.10").add(new BigDecimal("2.205")) + " "
        + new BigDecimal("10").divide(new BigDecimal("4")));

    List<String> lista = new ArrayList<>(Arrays.asList("pera", "uva", "abacaxi", "kiwi", "banana"));
    Collections.sort(lista);
    System.out.println("ArrayList ordenada: " + lista);
    lista.sort(Comparator.comparingInt(String::length).thenComparing(Comparator.reverseOrder()));
    System.out.println("ordenada por tamanho: " + lista);
    Iterator<String> iterador = lista.iterator();
    while (iterador.hasNext()) {
      if (iterador.next().length() == 4) {
        iterador.remove();
      }
    }
    System.out.println("remocao pelo iterador: " + lista
        + " binarySearch=" + Collections.binarySearch(Arrays.asList(1, 3, 5, 7, 9), 7));

    Map<String, Integer> porHash = new HashMap<>();
    Map<String, Integer> porInsercao = new LinkedHashMap<>();
    for (String palavra : "um dois tres quatro cinco seis um dois".split(" ")) {
      porHash.merge(palavra, 1, Integer::sum);
      porInsercao.merge(palavra, 1, Integer::sum);
    }
    System.out.println("HashMap ordenado: " + new TreeMap<>(porHash));
    System.out.println("LinkedHashMap: " + porInsercao);
    TreeMap<Integer, String> arvore = new TreeMap<>();
    for (int i = 10; i >= 1; i -= 3) {
      arvore.put(i, "v" + i);
    }
    System.out.println("TreeMap: " + arvore + " teto(5)=" + arvore.ceilingKey(5)
        + " cabeca(7)=" + arvore.headMap(7));

    Set<Integer> conjunto = new HashSet<>();
    for (int i = 0; i < 1000; i++) {
      conjunto.add(i % 37);
    }
    System.out.println(
        "HashSet: tamanho=" + conjunto.size() + " ordenado=" + new TreeSet<>(conjunto).headSet(5));

    Deque<Integer> pilha = new ArrayDeque<>();
    pilha.push(1);
    pilha.push(2);
    pilha.addLast(3);
    System.out.println("ArrayDeque: " + pilha.pop() + " " + pilha.pollLast() + " " + pilha);
    PriorityQueue<Integer> prioridade = new PriorityQueue<>(Arrays.asList(5, 1, 4, 2, 3));
    StringBuilder ordem = new StringBuilder();
    while (!prioridade.isEmpty()) {
      ordem.append(prioridade.poll());
    }
    System.out.println("PriorityQueue: " + ordem);

    List<Integer> imutavel = Collections.unmodifiableList(Arrays.asList(1, 2));
    try {
      imutavel.add(3);
    } catch (UnsupportedOperationException e) {
      System.out.println("lista imutavel: " + e.getClass().getName());
    }
    System.out.println("List.of e Map.of: " + List.of(1, 2, 3) + " " + Map.of("k", "v"));

    int[] numeros = {9, 3, 7, 1, 5};
    Arrays.sort(numeros);
    System.out.println("Arrays: " + Arrays.toString(numeros) + " "
        + Arrays.equals(numeros, new int[] {1, 3, 5, 7, 9}) + " "
        + Arrays.hashCode(new int[] {1, 2}));

    System.out.println("streams: " + IntStream.rangeClosed(1, 10).filter(n -> n % 2 == 0).sum()
        + " "
        + lista.stream()
            .map(s -> s.toUpperCase(Locale.ROOT))
            .collect(Collectors.joining(",", "<", ">"))
        + " "
        + IntStream.range(0, 20).boxed().collect(
            Collectors.groupingBy(n -> n % 3, TreeMap::new, Collectors.counting())));

    Matcher correspondencia =
        Pattern.compile("(\\w+)@(\\w+)\\.com").matcher("contato: ana@exemplo.com.");
    System.out.println("regex: " + correspondencia.find() + " " + correspondencia.group(1) + " "
        + correspondencia.group(2) + " "
        + "a1b22c333".replaceAll("[0-9]+", "#") + " "
        + "x".matches("[a-z]"));
    System.out.println("MARCADOR d0 strings-e-colecoes");
  }

  static BigInteger fatorial(int n) {
    BigInteger resultado = BigInteger.ONE;
    for (int i = 2; i <= n; i++) {
      resultado = resultado.multiply(BigInteger.valueOf(i));
    }
    return resultado;
  }
}
