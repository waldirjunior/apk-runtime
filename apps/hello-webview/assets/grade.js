// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A grade de texto da página: o texto do campo de entrada, que fica fora da vista, com uma linha do DOM
// por linha dele. Copiar, colar, cortar e desfazer são os do próprio campo. As linhas que não cabem ficam
// para cima, e a roda do mouse as mostra.
// Fala com o app pelo objeto `ponte` (WebViewCompat.addWebMessageListener), em mensagens "tipo valor".
"use strict";

const grade = document.getElementById("grade");
const entrada = document.getElementById("entrada");
let linhas = [""];
let colunas = 0;
let visiveis = 0;

const avisar = (tipo, valor) => ponte.postMessage(`${tipo} ${valor}`);

function larguraDaLetra() {
  const regua = document.createElement("span");
  regua.textContent = "0".repeat(100);
  grade.append(regua);
  const largura = regua.getBoundingClientRect().width / 100;
  regua.remove();
  return largura;
}

function quebrar(texto) {
  return texto.split("\n").flatMap((linha) => {
    const letras = [...linha];
    const partes = [];
    do {
      partes.push(letras.splice(0, colunas || letras.length).join(""));
    } while (letras.length > 0);
    return partes;
  });
}

function desenhar() {
  linhas = quebrar(entrada.value);
  grade.replaceChildren(
    ...linhas.map((texto) => {
      const linha = document.createElement("div");
      linha.textContent = texto;
      return linha;
    }),
  );
  grade.scrollTop = grade.scrollHeight;
}

function medir() {
  const area = grade.getBoundingClientRect();
  const novas = [Math.floor(area.width / larguraDaLetra()), Math.floor(area.height / 20)];
  if (novas[0] === colunas && novas[1] === visiveis) return;
  [colunas, visiveis] = novas;
  document.getElementById("tamanho").textContent = `${colunas} x ${visiveis}`;
  desenhar();
  avisar("tamanho", `${colunas}x${visiveis} a ${devicePixelRatio}`);
}

function escrever(texto) {
  entrada.value += texto;
  desenhar();
}

entrada.addEventListener("input", () => {
  desenhar();
  avisar("linha", linhas.at(-1));
});

entrada.addEventListener("focus", () => avisar("foco", "página"));
entrada.addEventListener("blur", () => avisar("foco", "fora"));
document.addEventListener("click", () => entrada.focus());

ponte.onmessage = (mensagem) => {
  escrever(`${mensagem.data}\n`);
  avisar("recebida", mensagem.data);
};

// O app carrega a página antes de dar tamanho ao WebView, e sem colunas não há onde quebrar a linha.
const comTamanho = new Promise((resolver) => {
  new ResizeObserver(() => {
    medir();
    if (colunas > 0) resolver();
  }).observe(grade);
});
Promise.all([comTamanho, document.getElementById("marca").decode()]).then(() => {
  escrever("Digite aqui: ação, útil, 日本.\n");
  avisar("pronta", window.saudacaoDoApp);
});
