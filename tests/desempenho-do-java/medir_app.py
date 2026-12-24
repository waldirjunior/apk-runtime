# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Um app de verdade em instruções da máquina, aberto na janela de teste pelo programa do Runtime.

  medir_app.py PACOTE_DO_RUNTIME APK PACOTE_DO_APP PARADO_S [OPCAO_DA_VM...]

Imprime o que o processo gastou até parar de abrir e, com o app parado e à vista, as instruções por
segundo e a CPU."""

from __future__ import annotations

import subprocess
import sys
import tempfile
import time
from pathlib import Path

from medir_custo_do_java import contadores, processo_da_vm
from memoria_e_repouso import cpu_por_thread

ABRIR_S = 25
PROGRAMA = ("-cp", "/system/framework/servicos.jar", "apkruntime.servicos.ProcessoDoApp")


def main() -> None:
    pacote, apk, app, parado_s, *opcoes = sys.argv[1:]
    comando = str(Path(pacote).resolve() / "apk-runtime")
    with tempfile.TemporaryDirectory() as pasta:
        subprocess.run([comando, "--raiz", pasta, "instalar", apk], check=True, capture_output=True)
        with (Path(pasta) / "log.txt").open("w+", encoding="utf-8") as log:
            processo = subprocess.Popen(
                [
                    *(comando, "--raiz", pasta, "executar", app, "--janela-de-teste"),
                    *("--", *opcoes, *PROGRAMA, f"/data/app/{app}/base.apk"),
                ],
                stdin=subprocess.DEVNULL,
                stdout=log,
                stderr=log,
                start_new_session=True,
            )
            time.sleep(ABRIR_S)
            vm = processo_da_vm(processo.pid)
            if processo.poll() is not None:
                log.seek(0)
                raise SystemExit(f"FALHA: o app terminou:\n{log.read()[-3000:]}")
            abrir, _ = contadores(vm)
            threads = cpu_por_thread(vm)
            inicio = time.perf_counter()
            time.sleep(int(parado_s))
            fim, _ = contadores(vm)
            durou = time.perf_counter() - inicio
            gastos = sorted(
                ((ns - threads.get(t, 0), t[1]) for t, ns in cpu_por_thread(vm).items()),
                reverse=True,
            )
            subprocess.run(["kill", "-TERM", str(vm)], check=True)
            print(f"  instruções nos primeiros {ABRIR_S} s: {abrir / 1e9:.1f} bilhões")
            print(f"  parado: {(fim - abrir) / durou / 1e6:.1f} milhões de instruções por segundo")
            print(f"  parado: {sum(ns for ns, _ in gastos) / durou / 1e7:.2f}% de um núcleo")
            print("  threads: " + ", ".join(f"{n} {ns / 1e6:.0f} ms" for ns, n in gastos[:4]))
            processo.wait(timeout=30)


if __name__ == "__main__":
    main()
