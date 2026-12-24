// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package b2;

import android.content.res.ApkAssets;
import android.content.res.AssetManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.ImageFormat;
import android.graphics.Rect;
import android.graphics.YuvImage;
import android.os.Binder;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;
import android.os.Process;
import android.os.SystemClock;
import android.os.Trace;
import android.text.AndroidCharacter;
import android.util.EventLog;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.FileDescriptor;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * Programa da meta B.2: com o libandroid_runtime do Runtime carregado, chama nativos de android.os,
 * android.util, android.content.res e android.graphics e imprime um marcador por grupo. Recebe o
 * caminho de um zip com assets/ola.txt.
 */
public final class NativosDoFramework {
  private NativosDoFramework() {}

  public static void main(String[] args) throws Exception {
    System.loadLibrary("android_runtime");
    propriedadesERelogio();
    parcel();
    binder();
    filaDeMensagens();
    util();
    recursos(args[0]);
    graficos();
  }

  private static void verificar(boolean condicao, String descricao) {
    if (!condicao) {
      throw new AssertionError(descricao);
    }
  }

  private static void propriedadesERelogio() {
    long antes = SystemClock.uptimeMillis();
    long depois = SystemClock.uptimeMillis();
    verificar(antes > 0 && depois >= antes, "uptimeMillis");
    verificar(SystemClock.elapsedRealtimeNanos() > 0, "elapsedRealtimeNanos");
    System.out.println("android.os Build: SDK_INT=" + Build.VERSION.SDK_INT
        + " RELEASE=" + Build.VERSION.RELEASE + " MODEL=" + Build.MODEL + " ID=" + Build.ID);
    System.out.println("android.os SystemClock: monotônico");
  }

  private static void parcel() throws IOException {
    Parcel p = Parcel.obtain();
    p.writeInt(42);
    p.writeLong(-7L);
    p.writeString("olá, Parcel");
    p.writeByteArray(new byte[] {1, 2, 3});
    p.writeDouble(0.5);
    byte[] serializado = p.marshall();
    p.recycle();

    Parcel q = Parcel.obtain();
    q.unmarshall(serializado, 0, serializado.length);
    q.setDataPosition(0);
    verificar(q.readInt() == 42, "readInt");
    verificar(q.readLong() == -7L, "readLong");
    verificar("olá, Parcel".equals(q.readString()), "readString");
    verificar(Arrays.equals(new byte[] {1, 2, 3}, q.createByteArray()), "createByteArray");
    verificar(q.readDouble() == 0.5, "readDouble");
    q.recycle();
    System.out.println("android.os Parcel: " + serializado.length + " bytes ida e volta");

    Binder binder = new Binder();
    Parcel objetos = Parcel.obtain();
    objetos.writeInterfaceToken("b2.IExemplo");
    objetos.writeStrongBinder(binder);
    objetos.writeFileDescriptor(FileDescriptor.out);
    objetos.setDataPosition(0);
    objetos.enforceInterface("b2.IExemplo");
    verificar(objetos.readStrongBinder() == binder, "readStrongBinder devolve o mesmo objeto");
    ParcelFileDescriptor descritor = objetos.readFileDescriptor();
    verificar(descritor != null && descritor.getFd() != 1, "readFileDescriptor devolve uma cópia");
    descritor.close();
    verificar(objetos.hasFileDescriptors(), "hasFileDescriptors");
    try {
      objetos.marshall();
      throw new AssertionError("marshall com objetos");
    } catch (RuntimeException esperada) {
      verificar(esperada.getMessage().contains("Binder objects"), "mensagem do marshall");
    }
    objetos.setDataPosition(0);
    try {
      objetos.enforceInterface("b2.IOutra");
      throw new AssertionError("enforceInterface com outra interface");
    } catch (SecurityException esperada) {
      System.out.println("android.os Parcel: binder, descritor e token de interface");
    }
    objetos.recycle();
  }

  private static void binder() {
    verificar(Binder.getCallingUid() == Process.myUid(), "getCallingUid");
    verificar(Binder.getCallingPid() == Process.myPid(), "getCallingPid");
    long token = Binder.clearCallingIdentity();
    verificar(Binder.getCallingUid() == Process.myUid(), "identidade limpa");
    Binder.restoreCallingIdentity(token);
    System.out.println("android.os Binder: identidade de chamada do processo");
  }

  private static void filaDeMensagens() {
    Looper.prepare();
    Handler handler = new Handler(Looper.myLooper());
    final long inicio = SystemClock.uptimeMillis();
    final StringBuilder ordem = new StringBuilder();
    handler.postDelayed(() -> {
      ordem.append("atrasada");
      Looper.myLooper().quitSafely();
    }, 50);
    handler.post(() -> ordem.append("imediata,"));
    Thread outra = new Thread(() -> handler.post(() -> ordem.append("de outra thread,")));
    outra.start();
    Looper.loop();
    verificar(SystemClock.uptimeMillis() - inicio >= 50, "postDelayed esperou");
    System.out.println("android.os MessageQueue: " + ordem);
  }

  private static void util() {
    Trace.beginSection("b2");
    Trace.endSection();
    verificar(Log.i("b2", "mensagem de teste do Log") > 0, "Log.i");
    EventLog.writeEvent(1000, "b2");
    byte[] larguras = new byte[1];
    AndroidCharacter.getEastAsianWidths(new char[] {'\u4e00'}, 0, 1, larguras);
    verificar(larguras[0] == AndroidCharacter.EAST_ASIAN_WIDTH_WIDE, "largura do Leste Asiático");
    System.out.println("android.util Log, EventLog e Trace; android.text AndroidCharacter (ICU)");
  }

  // Sem o framework-res, que o AssetManager público carrega de /system (B.4), os assets vêm só do
  // zip dado: o AssetManager é criado pelo construtor que não carrega os recursos do sistema e
  // recebe o zip direto pelo nativo.
  private static void recursos(String zip) throws Exception {
    ApkAssets apk = ApkAssets.loadFromPath(zip);
    Constructor<AssetManager> construtor = AssetManager.class.getDeclaredConstructor(boolean.class);
    construtor.setAccessible(true);
    AssetManager assets = construtor.newInstance(false);
    Field objeto = AssetManager.class.getDeclaredField("mObject");
    objeto.setAccessible(true);
    Method definir = AssetManager.class.getDeclaredMethod(
        "nativeSetApkAssets", long.class, ApkAssets[].class, boolean.class, boolean.class);
    definir.setAccessible(true);
    definir.invoke(null, objeto.getLong(assets), new ApkAssets[] {apk}, false, false);
    try (InputStream entrada = assets.open("ola.txt")) {
      byte[] conteudo = new byte[64];
      int lidos = entrada.read(conteudo);
      System.out.println("android.content.res ApkAssets e AssetManager: assets/ola.txt = "
          + new String(conteudo, 0, lidos, StandardCharsets.UTF_8).trim());
    }
    assets.close();
    apk.close();
  }
  // Os nativos de android.graphics, registrados pelo registro de hospedeiro do libhwui; os de
  // YuvImage ficam fora do Runtime (o YuvToJpegEncoder.cpp pede o libultrahdr) e falham pelo nome.
  private static void graficos() {
    Bitmap bitmap = Bitmap.createBitmap(4, 4, Bitmap.Config.ARGB_8888);
    new Canvas(bitmap).drawColor(0xff336699);
    verificar(bitmap.getPixel(3, 3) == 0xff336699, "cor lida do Bitmap");
    System.out.println("android.graphics Bitmap e Canvas: cor desenhada lida de volta");
    YuvImage imagem = new YuvImage(new byte[16 * 16 * 3 / 2], ImageFormat.NV21, 16, 16, null);
    try {
      imagem.compressToJpeg(new Rect(0, 0, 16, 16), 80, new ByteArrayOutputStream());
      throw new AssertionError("YuvImage.compressToJpeg foi atendido");
    } catch (UnsatisfiedLinkError e) {
      verificar(e.getMessage().contains("android.graphics.YuvImage.nativeCompressToJpeg("),
          "mensagem sem o nome do nativo: " + e.getMessage());
      System.out.println("android.graphics YuvImage: UnsatisfiedLinkError em "
          + "android.graphics.YuvImage.nativeCompressToJpeg");
    }
  }
}
