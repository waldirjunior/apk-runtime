// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package b6;

import android.view.SurfaceControl;

/**
 * Programa da fronteira de composição (Degrau B, B.6; ADR 0013): transações vazias criadas,
 * juntadas, aplicadas e liberadas pelos nativos do Runtime; um setter sobre um SurfaceControl
 * inválido lança a exceção do próprio framework; um nativo de SurfaceControl que o Runtime não
 * registra falha pelo nome. Imprime uma linha por conferência.
 */
public final class Composicao {
  private Composicao() {}

  public static void main(String[] args) {
    System.loadLibrary("android_runtime");
    SurfaceControl.Transaction a = new SurfaceControl.Transaction();
    SurfaceControl.Transaction b = new SurfaceControl.Transaction();
    a.merge(b).apply();
    b.apply();
    System.out.println("ok transações vazias criadas, juntadas e aplicadas");
    a.close();
    b.close();
    System.out.println("ok transações liberadas");
    try (SurfaceControl.Transaction t = new SurfaceControl.Transaction()) {
      t.setAlpha(new SurfaceControl(), 0.5f);
      System.out.println("FALHA setter sobre SurfaceControl inválido não lançou");
    } catch (NullPointerException e) {
      System.out.println("ok setter sobre SurfaceControl inválido: " + e.getClass().getName());
    }
    try {
      SurfaceControl.getGPUContextPriority();
      System.out.println("FALHA nativo não atendido respondeu");
    } catch (UnsatisfiedLinkError e) {
      String mensagem = String.valueOf(e.getMessage());
      System.out.println(mensagem.contains("nativeGetGPUContextPriority")
              ? "ok nativo não atendido falha pelo nome: nativeGetGPUContextPriority"
              : "FALHA " + mensagem);
    }
  }
}
