// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package graficos;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.os.SharedMemory;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.Base64;

/**
 * Programa da pilha gráfica do Degrau B: com o libandroid_runtime do Runtime carregado e o mapa de
 * fontes do sistema montado pelo caminho do framework (o que handleBindApplication faz quando o
 * system_server não entrega o mapa serializado), mede texto, desenha num Canvas sobre um Bitmap,
 * codifica e decodifica PNG, JPEG e WebP e imprime uma linha por caso. As larguras, medidas com o
 * Paint padrão do Android (com hinting, sem posicionamento subpixel), saem como números, para o
 * teste conferir contra as métricas lidas do arquivo da Roboto.
 */
public final class PilhaGrafica {
  private static final String DIGITOS = "0123456789";
  private static final String FORA_DA_ROBOTO = "\u4e2d";
  private static final float TAMANHO = 100f;

  /** Vermelho, verde e azul diferentes: trocar dois canais muda a cor. */
  private static final int COR = 0xff112233;

  /** Imagens de 16 x 16 só com COR, feitas fora do Runtime. */
  private static final String PNG =
      "iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAGUlEQVR42mMUVDJmIAUwMZAIRjWMahg6"
      + "GgBrkQCG6BIUEwAAAABJRU5ErkJggg==";
  private static final String JPEG =
      "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAIBAQEBAQIBAQECAgICAgQDAgICAgUEBAMEBgUGBgYFBgYG"
      + "BwkIBgcJBwYGCAsICQoKCgoKBggLDAsKDAkKCgr/2wBDAQICAgICAgUDAwUKBwYHCgoKCgoKCgoKCgoK"
      + "CgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgr/wAARCAAQABADASIAAhEBAxEB/8QA"
      + "HwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIh"
      + "MUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVW"
      + "V1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXG"
      + "x8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQF"
      + "BgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAV"
      + "YnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOE"
      + "hYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq"
      + "8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD8e6KKK+sPlz//2Q==";
  private static final String WEBP = "UklGRh4AAABXRUJQVlA4TBEAAAAvD8ADAAdQkUZ0pv+BiOh/AAA=";

  private PilhaGrafica() {}

  public static void main(String[] args) throws Exception {
    System.loadLibrary("android_runtime");
    Typeface.setSystemFontMap((SharedMemory) null);
    fontes();
    desenho();
    codecs();
    cores();
    caractereForaDaRoboto();
  }

  private static void verificar(boolean condicao, String descricao) {
    if (!condicao) {
      throw new AssertionError(descricao);
    }
  }

  private static Paint pincelDeTexto() {
    Paint pincel = new Paint();
    pincel.setTypeface(Typeface.DEFAULT);
    pincel.setTextSize(TAMANHO);
    return pincel;
  }

  private static void fontes() {
    verificar(Typeface.DEFAULT != null, "Typeface.DEFAULT nulo");
    System.out.println("Typeface.DEFAULT: " + Typeface.DEFAULT.getSystemFontFamilyName() + ", "
        + Typeface.getSystemFontMap().size() + " nomes no mapa");
    Paint pincel = pincelDeTexto();
    System.out.println(
        "measureText " + DIGITOS + " " + TAMANHO + ": " + pincel.measureText(DIGITOS));
  }

  private static int foraDoBranco(Bitmap bitmap, Rect dentro, boolean contarDentro) {
    int contados = 0;
    for (int y = 0; y < bitmap.getHeight(); y++) {
      for (int x = 0; x < bitmap.getWidth(); x++) {
        if (dentro.contains(x, y) == contarDentro && bitmap.getPixel(x, y) != Color.WHITE) {
          contados++;
        }
      }
    }
    return contados;
  }

  private static void desenho() {
    Bitmap bitmap = Bitmap.createBitmap(320, 120, Bitmap.Config.ARGB_8888);
    Canvas canvas = new Canvas(bitmap);
    canvas.drawColor(Color.WHITE);
    Paint cheio = new Paint();
    cheio.setColor(0xff2e7d32);
    Rect forma = new Rect(10, 10, 60, 50);
    canvas.drawRect(forma, cheio);
    for (int y = 0; y < bitmap.getHeight(); y++) {
      for (int x = 0; x < 100; x++) {
        int esperado = forma.contains(x, y) ? 0xff2e7d32 : Color.WHITE;
        verificar(bitmap.getPixel(x, y) == esperado, "pixel da forma em " + x + "," + y);
      }
    }
    System.out.println("Canvas sobre Bitmap: retângulo com a cor exata, fundo intacto");

    Paint texto = new Paint(Paint.ANTI_ALIAS_FLAG);
    texto.setTypeface(Typeface.DEFAULT);
    texto.setTextSize(60f);
    texto.setColor(Color.BLACK);
    String palavra = "APK";
    Rect caixa = new Rect();
    texto.getTextBounds(palavra, 0, palavra.length(), caixa);
    int x = 120;
    int y = 90;
    caixa.offset(x, y);
    canvas.drawText(palavra, x, y, texto);
    Rect comBorda = new Rect(caixa.left - 1, caixa.top - 1, caixa.right + 1, caixa.bottom + 1);
    int dentro = foraDoBranco(bitmap, comBorda, true);
    int fora = foraDoBranco(bitmap, comBorda, false) - (forma.width() * forma.height());
    verificar(dentro * 10 > caixa.width() * caixa.height(),
        "texto cobre " + dentro + " pixels da caixa " + caixa);
    verificar(fora == 0, fora + " pixels de texto fora da caixa " + caixa);
    System.out.println("Canvas sobre Bitmap: texto dentro da caixa medida, nada fora dela");
  }

  private static Bitmap padrao() {
    Bitmap bitmap = Bitmap.createBitmap(64, 48, Bitmap.Config.ARGB_8888);
    for (int y = 0; y < bitmap.getHeight(); y++) {
      for (int x = 0; x < bitmap.getWidth(); x++) {
        bitmap.setPixel(x, y, Color.rgb(x * 4, y * 5, (x * y) & 0xff));
      }
    }
    return bitmap;
  }

  private static byte[] comprimir(Bitmap bitmap, Bitmap.CompressFormat formato, int qualidade) {
    ByteArrayOutputStream saida = new ByteArrayOutputStream();
    verificar(bitmap.compress(formato, qualidade, saida), "compress " + formato);
    return saida.toByteArray();
  }

  private static void codecs() {
    Bitmap original = padrao();

    byte[] png = comprimir(original, Bitmap.CompressFormat.PNG, 100);
    verificar(png[0] == (byte) 0x89 && png[1] == 'P' && png[2] == 'N' && png[3] == 'G',
        "assinatura do PNG");
    Bitmap dePng = BitmapFactory.decodeByteArray(png, 0, png.length);
    verificar(dePng.getWidth() == 64 && dePng.getHeight() == 48, "dimensões do PNG");
    for (int y = 0; y < 48; y++) {
      for (int x = 0; x < 64; x++) {
        verificar(
            dePng.getPixel(x, y) == original.getPixel(x, y), "pixel do PNG em " + x + "," + y);
      }
    }
    System.out.println("PNG: " + dePng.getWidth() + "x" + dePng.getHeight() + ", pixels iguais");

    byte[] jpeg = comprimir(original, Bitmap.CompressFormat.JPEG, 90);
    verificar(jpeg[0] == (byte) 0xff && jpeg[1] == (byte) 0xd8, "assinatura do JPEG");
    Bitmap deJpeg = BitmapFactory.decodeStream(new ByteArrayInputStream(jpeg));
    System.out.println("JPEG: " + deJpeg.getWidth() + "x" + deJpeg.getHeight());

    byte[] webp = comprimir(original, Bitmap.CompressFormat.WEBP_LOSSY, 80);
    verificar(
        webp[0] == 'R' && webp[1] == 'I' && webp[8] == 'W' && webp[9] == 'E', "assinatura do WebP");
    Bitmap deWebp = BitmapFactory.decodeByteArray(webp, 0, webp.length);
    System.out.println("WebP: " + deWebp.getWidth() + "x" + deWebp.getHeight());
  }

  /** Os pixels na memória na ordem do Android, R, G, B e A, e as cores de imagens de fora. */
  private static void cores() {
    Bitmap bitmap = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888);
    bitmap.setPixel(0, 0, COR);
    ByteBuffer lidos = ByteBuffer.allocate(4);
    bitmap.copyPixelsToBuffer(lidos);
    byte[] rgba = {0x11, 0x22, 0x33, (byte) 0xff};
    verificar(
        Arrays.equals(lidos.array(), rgba), "bytes do pixel " + Arrays.toString(lidos.array()));
    byte[] outra = {0x44, 0x55, 0x66, (byte) 0xff};
    bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(outra));
    verificar(bitmap.getPixel(0, 0) == 0xff445566, "pixel " + hexa(bitmap.getPixel(0, 0)));
    System.out.println("Bitmap: pixels em RGBA na memória, nos dois sentidos");

    for (String imagem : new String[] {PNG, JPEG, WEBP}) {
      byte[] bytes = Base64.getDecoder().decode(imagem);
      int pixel = BitmapFactory.decodeByteArray(bytes, 0, bytes.length).getPixel(8, 8);
      int diferenca = Math.max(Math.abs(Color.red(pixel) - Color.red(COR)),
          Math.max(Math.abs(Color.green(pixel) - Color.green(COR)),
              Math.abs(Color.blue(pixel) - Color.blue(COR))));
      verificar(diferenca <= 2, "imagem decodificada com " + hexa(pixel));
    }
    System.out.println("PNG, JPEG e WebP de fora: a cor certa");
  }

  private static String hexa(int pixel) {
    return Integer.toHexString(pixel);
  }

  private static void caractereForaDaRoboto() {
    Paint pincel = pincelDeTexto();
    float largura = pincel.measureText(FORA_DA_ROBOTO);
    Bitmap bitmap = Bitmap.createBitmap(200, 150, Bitmap.Config.ARGB_8888);
    new Canvas(bitmap).drawText(FORA_DA_ROBOTO, 20, 120, pincel);
    System.out.println("measureText U+4E2D " + TAMANHO + ": " + largura);
  }
}
