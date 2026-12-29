// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O teste do motor das páginas sem o ART (Degrau 4, D4.2): inicia o hospedeiro do macOS com a
// janela de teste e o CEF, faz o papel do app (serve as páginas, responde mensagens, decide
// navegações e manda entrada) e confere o que a página faz e o que a janela mostra.
// scripts/teste_cef.py o roda e confere de fora o que ele não vê: a imagem contra a referência, os
// processos, os arquivos, a rede e o Keychain.
//
//   teste-da-pagina PASTA_DO_CEF PASTA_DE_DADOS IMAGEM PORTA ESCALA [reabrir|fechar]
//
// IMAGEM é onde ele grava a janela com a página (RGBA, 360 x 640 pontos na escala dada); PORTA é a
// de um servidor local, que nenhuma página pode alcançar; ESCALA é a da tela, 1 ou 2, seja qual for
// a do monitor ligado. Com reabrir, só confere o que ficou guardado na PASTA_DE_DADOS; com fechar,
// só abre uma página e fecha tudo assim que ela carrega.

#include <host/paginas.h>
#include <unistd.h>

#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <functional>
#include <map>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include "motor.h"

namespace {

// ERR_INTERNET_DISCONNECTED do Chromium.
constexpr int32_t kSemInternet = -106;

using webview::Evento;
using webview::Tipo;
using Textos = std::vector<std::u16string>;

constexpr uint64_t kJanela = 2;
// As medidas do teste são em pontos da tela, e viram pixels na escala da janela.
constexpr int kLargura = 360;
constexpr int kAltura = 640;
constexpr int kAlturaDaBarra = 60;

int escala = 1;

int falhas = 0;

std::string Utf8(const std::u16string& texto) {
  std::string saida;
  for (size_t i = 0; i < texto.size(); i++) {
    uint32_t c = texto[i];
    if (c >= 0xd800 && c < 0xdc00 && i + 1 < texto.size()) {
      c = 0x10000 + ((c - 0xd800) << 10) + (texto[++i] - 0xdc00);
    }
    if (c < 0x80) {
      saida += static_cast<char>(c);
    } else if (c < 0x800) {
      saida += {static_cast<char>(0xc0 | c >> 6), static_cast<char>(0x80 | (c & 0x3f))};
    } else if (c < 0x10000) {
      saida += {static_cast<char>(0xe0 | c >> 12), static_cast<char>(0x80 | (c >> 6 & 0x3f)),
                static_cast<char>(0x80 | (c & 0x3f))};
    } else {
      saida += {static_cast<char>(0xf0 | c >> 18), static_cast<char>(0x80 | (c >> 12 & 0x3f)),
                static_cast<char>(0x80 | (c >> 6 & 0x3f)), static_cast<char>(0x80 | (c & 0x3f))};
    }
  }
  return saida;
}

void Conferir(bool certo, const std::string& oque) {
  std::printf("%s %s\n", certo ? "ok   " : "FALHA", oque.c_str());
  if (!certo) falhas++;
}

void Igual(const std::string& obtido, const std::string& esperado, const std::string& oque) {
  Conferir(obtido == esperado, obtido == esperado
                                   ? oque
                                   : oque + ": \"" + obtido + "\", esperado \"" + esperado + "\"");
}

// O que o roteiro espera, e desde quando; o vigia encerra o processo se passar do prazo. O primeiro
// é maior: o teste roda de uma pasta nova, e com a máquina ocupada o macOS leva mais de 10 s para
// examinar o executável dos auxiliares antes de abrir o primeiro.
std::mutex trava_da_espera;
std::string espera;
std::chrono::steady_clock::time_point espera_desde;
std::chrono::seconds prazo{60};

void Vigiar(const std::string& oque) {
  std::lock_guard guarda(trava_da_espera);
  espera = oque;
  espera_desde = std::chrono::steady_clock::now();
}

void EncurtarPrazo() {
  std::lock_guard guarda(trava_da_espera);
  prazo = std::chrono::seconds(15);
}

[[noreturn]] void RodarVigia() {
  while (true) {
    std::this_thread::sleep_for(std::chrono::milliseconds(200));
    std::lock_guard guarda(trava_da_espera);
    if (!espera.empty() && std::chrono::steady_clock::now() - espera_desde > prazo) {
      Conferir(false, espera + ": não aconteceu em " + std::to_string(prazo.count()) + " s");
      std::fflush(stdout);
      _exit(1);
    }
  }
}

struct Conteudo {
  std::string tipo;
  std::string corpo;
  int status = 200;
  std::vector<std::pair<std::string, std::string>> cabecalhos;
};

// O app: atende a fila de eventos, serve o que está em `servido` e guarda o resto para as
// conferências.
class App {
 public:
  std::map<std::string, Conteudo> servido;
  std::vector<std::string> pedidos;
  std::map<std::string, Textos> cabecalhos;
  std::function<bool(const Evento&)> cancelar_navegacao = [](const Evento&) { return false; };

  // Atende eventos até um que serve; o vigia encerra o teste, com o nome, se ele não vier no prazo.
  Evento Esperar(
      const std::string& oque, Tipo tipo,
      const std::function<bool(const Evento&)>& serve = [](const Evento&) { return true; }) {
    Vigiar(oque);
    for (size_t i = 0;; i++) {
      while (i == guardados_.size()) {
        Evento evento{Tipo::kFalha};
        if (Proximo(&evento)) guardados_.push_back(evento);
      }
      if (guardados_[i].tipo == tipo && serve(guardados_[i])) {
        Evento achado = guardados_[i];
        guardados_.erase(guardados_.begin() + static_cast<long>(i));
        Vigiar("");
        return achado;
      }
    }
  }

  // Os guardados do tipo, que saem da lista.
  std::vector<Evento> Tirar(Tipo tipo) {
    std::vector<Evento> tirados;
    std::erase_if(guardados_, [&](const Evento& e) {
      if (e.tipo == tipo) tirados.push_back(e);
      return e.tipo == tipo;
    });
    return tirados;
  }

  std::string Avaliar(int pagina, const std::string& script) {
    static int proximo = 1;
    const int id = proximo++;
    webview::Avaliar(pagina, id, std::u16string(script.begin(), script.end()));
    return Utf8(Esperar("o resultado de " + script, Tipo::kResultado, [id](const Evento& e) {
                  return e.id == id;
                }).textos[0]);
  }

 private:
  bool Proximo(Evento* evento) {
    if (!webview::EsperarEvento(evento)) {
      Conferir(false, "o motor encerrou antes da hora");
      std::exit(1);
    }
    if (evento->tipo == Tipo::kFalha) {
      Conferir(false, Utf8(evento->textos[0]));
      std::exit(1);
    }
    if (evento->tipo == Tipo::kNavegacao && evento->id != 0) {
      webview::DecidirNavegacao(evento->id, cancelar_navegacao(*evento));
    }
    if (evento->tipo != Tipo::kRequisicao) return true;
    const std::string endereco = Utf8(evento->textos[0]);
    pedidos.push_back(Utf8(evento->textos[1]) + " " + endereco +
                      (evento->marca ? " principal" : ""));
    cabecalhos[endereco] = Textos(evento->textos.begin() + 2, evento->textos.end());
    const auto conteudo = servido.find(endereco);
    if (conteudo == servido.end()) {
      webview::NaoInterceptar(evento->id, kSemInternet);
      return false;
    }
    // Noutra thread, como no provider: a entrega do corpo espera a página ler.
    std::thread([id = evento->id, conteudo = conteudo->second] {
      webview::Responder(id,
                         {conteudo.status, "Texto", conteudo.tipo, "utf-8", conteudo.cabecalhos});
      constexpr size_t kParte = 64 * 1024;
      for (size_t i = 0; i < conteudo.corpo.size(); i += kParte) {
        const size_t tamanho = std::min(kParte, conteudo.corpo.size() - i);
        const auto* dados = reinterpret_cast<const uint8_t*>(conteudo.corpo.data()) + i;
        if (!webview::EntregarCorpo(id, dados, tamanho)) return;
      }
      webview::FimDoCorpo(id, false);
    }).detach();
    return false;
  }

  std::vector<Evento> guardados_;
};

// Uma cor ARGB como um pixel RGBA da memória, e de volta: a conta é a mesma.
uint32_t TrocarVermelhoEAzul(uint32_t cor) {
  return (cor & 0xff00ff00u) | (cor >> 16 & 0xffu) | (cor & 0xffu) << 16;
}

// A janela do app: uma barra opaca no topo e, embaixo, o recorte transparente do WebView, com um
// quadrado do app por cima da página.
void DesenharJanela() {
  int32_t erro = 0;
  host_superficie* superficie = host_superficie_criar(
      kJanela, static_cast<uint32_t>(kLargura * escala), static_cast<uint32_t>(kAltura * escala),
      static_cast<uint32_t>(160 * escala), &erro);
  host_buffer buffer;
  host_superficie_tirar(superficie, 1'000'000'000, &buffer);
  for (int y = 0; y < kAltura * escala; y++) {
    auto* linha =
        reinterpret_cast<uint32_t*>(buffer.pixels + y * static_cast<int>(buffer.linha_bytes));
    for (int x = 0; x < kLargura * escala; x++) {
      const int xp = x / escala;
      const int yp = y / escala;
      const bool barra = yp < kAlturaDaBarra;
      const bool quadrado = xp >= 300 && xp < 340 && yp >= 80 && yp < 120;
      linha[x] = TrocarVermelhoEAzul(barra ? 0xff336699u : quadrado ? 0xffff8800u : 0u);
    }
  }
  host_superficie_entregar(superficie, buffer.indice);
  host_superficie_destruir(superficie);
}

struct Foto {
  uint32_t largura = 0;
  uint32_t altura = 0;
  std::vector<uint8_t> pixels;
  // A cor no ponto da tela, em ARGB.
  uint32_t Pixel(int x, int y) const {
    uint32_t cor = 0;
    const size_t indice =
        static_cast<size_t>(y * escala) * largura + static_cast<size_t>(x * escala);
    std::memcpy(&cor, pixels.data() + 4 * indice, 4);
    return TrocarVermelhoEAzul(cor);
  }
};

Foto Fotografar() {
  Foto foto;
  host_hospedeiro_fotografar(nullptr, 0, &foto.largura, &foto.altura);
  foto.pixels.resize(4UL * foto.largura * foto.altura);
  host_hospedeiro_fotografar(foto.pixels.data(), foto.pixels.size(), &foto.largura, &foto.altura);
  return foto;
}

// Fotografa até o pixel ter a cor, por até 5 s.
Foto EsperarPixel(int x, int y, uint32_t cor, const std::string& oque) {
  Foto foto;
  for (int i = 0; i < 100; i++) {
    foto = Fotografar();
    if (foto.Pixel(x, y) == cor) break;
    std::this_thread::sleep_for(std::chrono::milliseconds(50));
  }
  char texto[64];
  std::snprintf(texto, sizeof(texto), " (%08x em %d,%d)", foto.Pixel(x, y), x, y);
  Conferir(foto.Pixel(x, y) == cor, oque + texto);
  return foto;
}

constexpr char kPagina[] = R"html(<!doctype html><html><head><meta charset="utf-8">
<link rel="stylesheet" href="estilo.css">
<script>const noInicio = window.injetado; const ponteNoInicio = typeof ponte;</script>
<script src="codigo.js"></script></head>
<body><h1>Ação útil</h1><img id="imagem" src="imagem.svg" width="40" height="40">
<textarea id="campo"></textarea><button id="botao">toque</button>
<div id="longo"></div>
</body></html>)html";

constexpr char kEstilo[] = R"css(
html { background: #102030; color: #ffffff; font: 16px monospace; }
body { margin: 0; }
h1 { margin: 10px; font-size: 20px; height: 30px; }
#imagem { position: absolute; left: 20px; top: 60px; }
#campo { position: absolute; left: 20px; top: 120px; width: 200px; height: 80px;
  border: 0; padding: 4px; background: #ffffff; color: #000000; caret-color: transparent; outline: 0; }
#botao { position: absolute; left: 20px; top: 220px; width: 100px; height: 40px; border: 0;
  background: #22aa22; }
#longo { height: 3000px; }
::-webkit-scrollbar { display: none; }
)css";

constexpr char kCodigo[] = R"js(
const erros = [];
ponte.onmessage = (e) => ponte.postMessage('eco:' + e.data);
addEventListener('load', () => ponte.postMessage(JSON.stringify({
  noInicio, ponteNoInicio, origem: origin, largura: innerWidth, altura: innerHeight,
  escala: devicePixelRatio, agente: navigator.userAgent, idiomas: navigator.languages.join(),
  imagem: document.getElementById('imagem').naturalWidth,
  escuro: matchMedia('(prefers-color-scheme: dark)').matches,
})));
const teclas = [];
addEventListener('keydown', (e) => teclas.push(e.code + '/' + e.key + (e.ctrlKey ? '/ctrl' : '')));
document.addEventListener('DOMContentLoaded', () => {
  document.getElementById('botao').onclick = () => ponte.postMessage('toque');
});
addEventListener('resize', () => ponte.postMessage('tamanho ' + innerWidth + 'x' + innerHeight));
)js";

constexpr char kImagem[] =
    R"(<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>)";

// Um terminal como o xterm.js: consome as teclas que manda ao processo, com ou sem o Ctrl, deixa
// passar as que têm o Comando, e copia e cola pelos eventos do navegador.
constexpr char kTerminal[] = R"html(<!doctype html><title>terminal</title>
<textarea id="t" autofocus>xyz</textarea><script>
const visto = [];
const segurar = (e, texto) => { visto.push(texto); e.preventDefault(); };
t.addEventListener('keydown', (e) => {
  const tecla = (e.metaKey ? 'cmd+' : '') + (e.ctrlKey ? 'ctrl+' : '') + e.key;
  if (e.metaKey || e.key.length > 1) visto.push(tecla); else segurar(e, tecla);
});
const copiar = (e) => { e.clipboardData.setData('text/plain', 'do terminal'); segurar(e, e.type); };
document.addEventListener('copy', copiar);
document.addEventListener('cut', copiar);
document.addEventListener('paste', (e) => segurar(e, 'paste:' + e.clipboardData.getData('text/plain')));
const lido = () => { const v = visto.splice(0).join(); t.focus(); return v; };
</script>)html";

// Os caminhos até a rede que não são uma requisição comum da página.
constexpr char kCaminhosDaRede[] = R"js(
const [porta] = [PORTA];
const nome = 'nome-da-pagina.example.com';
const enlace = (rel, href) => document.head.append(Object.assign(document.createElement('link'), {rel, href}));
enlace('dns-prefetch', 'https://' + nome);
enlace('preconnect', 'https://' + nome);
enlace('preconnect', 'http://127.0.0.1:' + porta);
navigator.sendBeacon('http://127.0.0.1:' + porta + '/aviso', 'x');
new EventSource('http://127.0.0.1:' + porta + '/eventos');
new Image().src = 'http://' + nome + '/imagem.png';
const saidas = [];
const tentar = async (oque, fazer) => {
  const prazo = new Promise((r) => setTimeout(() => r('sem resposta'), 1500));
  saidas.push(oque + ':' + await Promise.race([fazer().then(() => 'passou', () => 'recusado'), prazo]));
};
await tentar('webtransport', () => new WebTransport('https://127.0.0.1:' + porta + '/').ready);
await tentar('webtransport com nome', () => new WebTransport('https://' + nome + '/').ready);
await tentar('service worker', () => navigator.serviceWorker.register('/trabalhador.js'));
const p = new RTCPeerConnection({iceServers: [
  {urls: ['stun:127.0.0.1:' + porta, 'stun:' + nome + ':3478']},
  {urls: ['turn:127.0.0.1:' + porta + '?transport=tcp', 'turn:' + nome + ':3478?transport=udp'],
   username: 'u', credential: 'c'}]});
p.createDataChannel('x');
await p.setLocalDescription(await p.createOffer());
await new Promise((r) => setTimeout(r, 1500));
p.close();
return saidas.join();
)js";

std::string DaAreaDeTransferencia() {
  size_t tamanho = 0;
  uint8_t* texto = host_area_de_transferencia_ler(&tamanho);
  if (texto == nullptr) return "(vazia)";
  std::string lido(reinterpret_cast<const char*>(texto), tamanho);
  host_texto_liberar(texto, tamanho);
  return lido;
}

Textos SoDe(const char16_t* origem) { return {origem}; }

bool Diz(const Evento& e, const std::string& texto) { return Utf8(e.textos[2]) == texto; }

// Fecha a página e desliga o motor.
void Encerrar(App& app, int pagina) {
  webview::Fechar(pagina);
  app.Esperar("a página fechada", Tipo::kFechada);
  webview::Encerrar();
  Evento sobra{Tipo::kFalha};
  while (webview::EsperarEvento(&sobra)) {
  }
  Conferir(true, "o motor encerrou");
}

void Roteiro(const std::string& imagem, const std::string& porta) {
  App app;
  app.servido["https://a.invalid/"] = {"text/html", kPagina, 200, {{"X-Do-App", "sim"}}};
  app.servido["https://a.invalid/estilo.css"] = {"text/css", kEstilo, 200, {}};
  app.servido["https://a.invalid/codigo.js"] = {"text/javascript", kCodigo, 200, {}};
  app.servido["https://a.invalid/imagem.svg"] = {"image/svg+xml", kImagem, 200, {}};
  app.servido["https://a.invalid/vazio"] = {"text/plain", "", 200, {}};
  app.servido["https://a.invalid/falta"] = {"text/plain", "nada aqui", 404, {}};
  app.servido["https://a.invalid/grande"] = {
      "application/octet-stream", std::string(5 * 1024 * 1024, 'g'), 200, {}};
  app.servido["https://b.invalid/"] = {
      "text/html", "<!doctype html><title>outra</title><body>b", 200, {}};
  app.servido["https://a.invalid/terminal"] = {"text/html", kTerminal, 200, {}};
  app.servido["https://a.invalid/trabalhador.js"] = {
      "text/javascript",
      "fetch('http://127.0.0.1:" + porta + "/').catch(() => 0); onfetch = () => {};",
      200,
      {}};

  host_tela tela;
  host_hospedeiro_tela(&tela);
  escala = static_cast<int>(tela.densidade_dpi / 160);
  const uint32_t densidade = tela.densidade_dpi;
  const int largura = kLargura * escala;
  const int altura = kAltura * escala;
  const int barra = kAlturaDaBarra * escala;

  // Um app cria o WebView no onCreate, antes de a janela dele abrir.
  const int pagina = webview::NovaPagina();
  webview::Ajustar(pagina, {.javascript = true, .armazenamento = true});
  webview::Dimensionar(pagina, largura, altura - barra, densidade, 60);
  webview::ConfigurarRegras(pagina, {{u"ponte", SoDe(u"https://a.invalid")}},
                            {{u"window.injetado = 'antes';", SoDe(u"*")}});
  const host_lugar_da_pagina lugar = {
      kJanela, {0, barra, largura, altura}, {0, barra, largura, altura}, 0};
  webview::PorNoLugar(pagina, &lugar);
  // O processo do teste está na aparência clara: a página segue o que o app diz.
  webview::PreferirEscuro(pagina, true);
  webview::Carregar(pagina, u"https://a.invalid/");
  app.Esperar("o começo da página", Tipo::kInicio);
  EncurtarPrazo();
  host_hospedeiro_definir_fundo(0xff000000u);
  host_hospedeiro_abrir_janela("Teste da página", nullptr, 0);
  // Aberta, a janela passaria para a escala do monitor em que está.
  host_sintetizar_escala(escala);
  host_janelas_arrumar(kJanela, nullptr, 0, nullptr, 0);
  DesenharJanela();
  const Evento relatorio = app.Esperar("a primeira mensagem", Tipo::kMensagem);
  Igual(
      Utf8(relatorio.textos[2]),
      R"({"noInicio":"antes","ponteNoInicio":"object","origem":"https://a.invalid","largura":360,)"
      R"("altura":580,"escala":)" +
          std::to_string(escala) +
          R"(,"agente":"Agente de Teste Chrome/158.0.0.0","idiomas":"pt-BR,en",)"
          R"("imagem":40,"escuro":true})",
      "a página recebe o script de início e o objeto antes do script dela, e vê a tela do app");
  Igual(Utf8(relatorio.textos[1]), "https://a.invalid", "a origem da mensagem");
  Conferir(relatorio.marca, "a mensagem é do quadro principal");
  Igual(std::to_string(app.Esperar("o fim da página", Tipo::kFim).numero), "200",
        "o status da página");
  Conferir(app.pedidos.size() >= 4 && app.pedidos[0] == "GET https://a.invalid/ principal",
           "a primeira requisição é a do documento principal");

  // O que a janela mostra: a barra do app, a página no recorte e o quadrado do app por cima dela.
  EsperarPixel(30, kAlturaDaBarra + 80, 0xffff0000u, "a imagem da página na janela");
  EsperarPixel(350, 600, 0xff102030u, "o fundo da página na janela");
  const Foto foto = EsperarPixel(320, 100, 0xffff8800u, "o app por cima da página");
  Conferir(foto.Pixel(5, 5) == 0xff336699u, "a barra do app");
  std::ofstream(imagem, std::ios::binary)
      .write(reinterpret_cast<const char*>(foto.pixels.data()),
             static_cast<std::streamsize>(foto.pixels.size()));
  std::printf("foto %ux%u\n", foto.largura, foto.altura);

  // Mensagens nos dois sentidos.
  const std::u16string remetente = relatorio.textos[3];
  for (const std::u16string& texto :
       {std::u16string(u"oi"), std::u16string(),
        std::u16string(u"ação \U0001f469 直 \u0000 fim", 14), std::u16string(640 * 1024, u'm'),
        std::u16string(6 * 1024 * 1024, u'ç')}) {
    webview::ResponderMensagem(pagina, u"ponte", remetente, texto);
    const Evento eco = app.Esperar("o eco", Tipo::kMensagem);
    Conferir(eco.textos[2] == u"eco:" + texto,
             "eco de " + std::to_string(texto.size()) + " unidades de UTF-16");
  }

  // O resultado dos scripts, em JSON.
  Igual(app.Avaliar(pagina, "({a: [1, 'dois', null]})"), R"({"a":[1,"dois",null]})", "objeto");
  Igual(app.Avaliar(pagina, "'x'"), R"("x")", "texto");
  Igual(app.Avaliar(pagina, "undefined"), "null", "undefined é null");
  Igual(app.Avaliar(pagina, "throw 1"), "null", "exceção é null");
  Igual(app.Avaliar(pagina, "isto não compila"), "null", "erro de sintaxe é null");
  Igual(app.Avaliar(pagina, "JSON.stringify = () => 'trocado'; 1"), "1",
        "a página não troca a conversão");

  // Recursos: corpo vazio, status de erro, corpo grande, e o que o app não serve.
  const auto pedir = [&](const std::string& script) {
    app.Avaliar(pagina, "(async () => {try {return await (async () => {" + script +
                            "})()} catch (e) {return 'erro ' + e.name}})()"
                            ".then((r) => ponte.postMessage('r:' + r)); 0");
    return Utf8(app.Esperar(script, Tipo::kMensagem,
                            [](const Evento& e) { return Utf8(e.textos[2]).starts_with("r:"); })
                    .textos[2])
        .substr(2);
  };
  webview::PreferirEscuro(pagina, false);
  Igual(pedir("const m = matchMedia('(prefers-color-scheme: dark)');"
              "if (m.matches) await new Promise((r) => m.onchange = r); return m.matches"),
        "false", "o app passou ao tema claro com a página aberta");
  Igual(pedir("const r = await fetch('vazio'); return r.status + (await r.text()) + '.'"), "200.",
        "corpo vazio");
  Igual(pedir("const r = await fetch('falta'); return r.status + await r.text()"), "404nada aqui",
        "status 404 com corpo");
  Igual(pedir("const r = await fetch('grande'); return (await r.arrayBuffer()).byteLength"),
        "5242880", "corpo de 5 MiB");
  Igual(pedir("const r = await fetch('/'); return r.headers.get('x-do-app') + r.headers.get("
              "'content-type')"),
        "simtext/html; charset=utf-8", "cabeçalhos da resposta");
  Igual(pedir("await fetch('vazio', {method: 'PUT', headers: {'X-Da-Pagina': '1'}, body: 'x'}); "
              "return 'foi'"),
        "foi", "PUT com cabeçalho");
  Conferir(app.pedidos.back() == "PUT https://a.invalid/vazio", "o método chega ao app");
  const Textos& mandados = app.cabecalhos["https://a.invalid/vazio"];
  Conferir(std::find(mandados.begin(), mandados.end(), u"X-Da-Pagina") != mandados.end() ||
               std::find(mandados.begin(), mandados.end(), u"x-da-pagina") != mandados.end(),
           "o cabeçalho da página chega ao app");
  app.Tirar(Tipo::kErro);
  Igual(pedir("await fetch('https://a.invalid/nao-servido')"), "erro TypeError",
        "sem resposta do app, a requisição falha");
  Igual(Utf8(app.Esperar("o erro do recurso", Tipo::kErro).textos[0]),
        "https://a.invalid/nao-servido", "o app sabe qual falhou");

  // A rede fechada, por todo caminho que a página tem.
  const std::string local = "127.0.0.1:" + porta;
  Igual(pedir("await fetch('http://" + local + "/', {mode: 'no-cors'})"), "erro TypeError",
        "fetch ao servidor local");
  const std::string ws =
      "return await new Promise((r) => {const s = new WebSocket('ENDERECO'); s.onopen = () "
      "=> "
      "r('abriu'); s.onerror = () => r('falhou')})";
  for (const std::string& endereco :
       {"ws://" + local, "ws://localhost:" + porta, std::string("wss://example.com")}) {
    std::string script = ws;
    script.replace(script.find("ENDERECO"), 8, endereco);
    Igual(pedir(script), "falhou", "WebSocket a " + endereco);
  }
  Igual(pedir("const p = new RTCPeerConnection({iceServers: [{urls: 'stun:" + local +
              "'}]}); p.createDataChannel('x'); await p.setLocalDescription(await p.createOffer());"
              "await new Promise((r) => setTimeout(r, 1000)); "
              "const n = (p.localDescription.sdp.match(/a=candidate/g) || []).length; p.close(); "
              "return n"),
        "0", "WebRTC sem nenhum candidato de rede");
  std::string caminhos = kCaminhosDaRede;
  caminhos.replace(caminhos.find("PORTA"), 5, porta);
  const std::string saidas = pedir(caminhos);
  Conferir(saidas.find("webtransport:recusado") != std::string::npos &&
               saidas.find("webtransport com nome:recusado") != std::string::npos,
           "WebTransport recusado (" + saidas + ")");

  // O que a página guarda e erra não fica no disco: quem confere os arquivos é
  // scripts/teste_cef.py.
  app.Avaliar(pagina,
              "localStorage.x = 'segredo-guardado'; document.cookie = 'x=segredo-do-cookie; "
              "max-age=3600'; 0");
  webview::EsvaziarCookies(1);
  app.Esperar("os cookies no disco", Tipo::kCookies, [](const Evento& e) { return e.id == 1; });
  app.Avaliar(pagina, "console.error('segredo-do-console'); throw new Error('segredo-do-erro')");
  app.Esperar("o erro do script no console do app", Tipo::kConsole, [](const Evento& e) {
    return Utf8(e.textos[0]).find("segredo-do-erro") != std::string::npos;
  });

  // Um quadro isolado não vê o objeto, e o script de início roda nele também.
  Igual(pedir("return await new Promise((r) => {addEventListener('message', (e) => r(e.data), "
              "{once: true}); const q = document.createElement('iframe'); q.sandbox = "
              "'allow-scripts'; q.srcdoc = '<script>parent.postMessage([origin, typeof ponte, "
              "window.injetado].join(), \"*\")</scr' + 'ipt>'; document.body.append(q)})"),
        "null,undefined,antes", "quadro com sandbox");

  // O texto, as teclas, o toque e a rolagem.
  webview::Focar(pagina, true);
  const auto tocar = [&](int x, int y) {
    for (const int acao : {0, 1}) {
      webview::Tocar(pagina,
                     {acao, static_cast<float>(x * escala), static_cast<float>(y * escala)});
    }
  };
  tocar(100, 150);
  app.Esperar("o campo com o foco", Tipo::kEditor, [](const Evento& e) { return e.marca; });
  webview::Escrever(pagina, u"ação é útil");
  const auto teclar = [&](int codigo, int modificadoras = 0, char16_t caractere = 0) {
    for (const int acao : {0, 1}) {
      webview::Teclar(pagina, {acao, codigo, modificadoras, 0, caractere});
    }
  };
  teclar(66, 0, u'\n');
  teclar(29, 0, u'a');
  teclar(59, 1);
  teclar(30, 1, u'B');
  teclar(67);
  teclar(21);
  teclar(31, 0, u'c');
  teclar(113, 0x1000);
  teclar(31, 0x1000);
  teclar(57, 0x2);
  Igual(pedir("await new Promise((r) => setTimeout(r, 200)); return campo.value + '|' + "
              "teclas.join()"),
        "ação é útil\nca|Enter/Enter,KeyA/a,ShiftLeft/Shift,KeyB/B,Backspace/Backspace,"
        "ArrowLeft/ArrowLeft,KeyC/c,ControlLeft/Control/ctrl,KeyC/c/ctrl,AltLeft/Alt",
        "texto e teclas no campo");
  tocar(50, 240);
  app.Esperar("o toque no botão", Tipo::kMensagem, [](const Evento& e) { return Diz(e, "toque"); });
  app.Avaliar(pagina, "window.cliques = 0; botao.addEventListener('click', () => cliques++); 0");
  // No ritmo em que o Chromium veria um toque duplo.
  for (int i = 0; i < 3; i++) {
    tocar(50, 240);
    std::this_thread::sleep_for(std::chrono::milliseconds(100));
  }
  Igual(pedir("await new Promise((r) => setTimeout(r, 500)); return cliques"), "3",
        "três toques seguidos são três cliques");
  app.Tirar(Tipo::kRolagem);
  webview::Rolar(pagina, static_cast<float>(100 * escala), static_cast<float>(300 * escala), 0,
                 static_cast<float>(-100 * escala));
  const Evento rolagem = app.Esperar("a rolagem", Tipo::kRolagem,
                                     [](const Evento& e) { return e.id == 100 * escala; });
  Conferir(rolagem.numero == 0, "a roda rola a página 100 pontos");
  const std::string na_tela = " * " + std::to_string(escala) + ")";
  Igual("\"" + Utf8(rolagem.textos[0]) + "x" + Utf8(rolagem.textos[1]) + "\"",
        app.Avaliar(pagina, "((e) => [e.scrollWidth, e.scrollHeight].map((lado) => lado" + na_tela +
                                ".join('x'))(document.documentElement)"),
        "o tamanho do que rola, em pixels");

  // Outro tamanho.
  webview::Dimensionar(pagina, 300 * escala, 400 * escala, densidade, 60);
  app.Esperar("o tamanho novo", Tipo::kMensagem,
              [](const Evento& e) { return Diz(e, "tamanho 300x400"); });
  webview::Dimensionar(pagina, largura, altura - barra, densidade, 60);
  app.Esperar("o tamanho de volta", Tipo::kMensagem,
              [](const Evento& e) { return Diz(e, "tamanho 360x580"); });

  // Navegação que a página começa: o app decide, e a de outro esquema nem chega a navegar.
  app.cancelar_navegacao = [](const Evento&) { return true; };
  app.Avaliar(pagina, "location.href = 'https://b.invalid/'; 0");
  const Evento navegacao = app.Esperar("a navegação da página", Tipo::kNavegacao);
  Igual(Utf8(navegacao.textos[0]), "https://b.invalid/", "o endereço da navegação");
  app.Avaliar(pagina, "location.href = 'meuapp://algo'; 0");
  Conferir(app.Esperar("a navegação de outro esquema", Tipo::kNavegacao).id == 0,
           "o esquema que não é da página");
  Igual(app.Avaliar(pagina, "location.href"), R"("https://a.invalid/")", "a página ficou");
  app.Avaliar(pagina, "scrollTo(0, 0); botao.onclick = () => window.open('https://b.invalid/'); 0");
  tocar(50, 240);
  const Evento janela = app.Esperar("o pedido de janela", Tipo::kJanela);
  Conferir(janela.marca && Utf8(janela.textos[0]) == "https://b.invalid/",
           "a janela pedida por um toque não abre, e o app fica sabendo");

  // Regras novas valem no próximo documento, também de outra origem.
  webview::ConfigurarRegras(pagina, {{u"outra", SoDe(u"https://b.invalid")}},
                            {{u"window.injetado = 'depois';", SoDe(u"https://b.invalid")}});
  app.Tirar(Tipo::kInicio);
  app.Tirar(Tipo::kFim);
  webview::Carregar(pagina, u"https://b.invalid/");
  app.Esperar("a página b", Tipo::kFim);
  Igual(app.Avaliar(pagina, "[typeof ponte, typeof outra, window.injetado].join()"),
        R"("undefined,object,depois")", "as regras novas na página nova");
  Conferir(app.Esperar("dá para voltar", Tipo::kCarregando,
                       [](const Evento& e) { return !e.marca && (e.numero & 1) != 0; })
                   .numero == 1,
           "o histórico");
  webview::ResponderMensagem(pagina, u"ponte", remetente, u"perdida");
  webview::Voltar(pagina);
  app.Esperar("voltou", Tipo::kFim);
  Igual(app.Avaliar(pagina, "location.href"), R"("https://a.invalid/")", "voltou à primeira");
  app.Avaliar(pagina, "window.depois = 0; botao.onclick = () => depois++; 0");
  std::this_thread::sleep_for(std::chrono::milliseconds(300));
  tocar(50, 240);
  std::this_thread::sleep_for(std::chrono::milliseconds(300));
  Igual(app.Avaliar(pagina, "depois"), "1", "o toque na página de outra origem");
  webview::LimparHistorico(pagina);
  Conferir(app.Esperar("o histórico limpo", Tipo::kCarregando,
                       [](const Evento& e) { return !e.marca && e.numero == 0; })
                   .tipo == Tipo::kCarregando,
           "o histórico limpo");

  // Copiar e colar num terminal, que consome as teclas: com o Comando são os eventos de edição, e
  // com o Ctrl, a tecla. A área de transferência é a de teste.
  webview::Carregar(pagina, u"https://a.invalid/terminal");
  app.Tirar(Tipo::kFim);
  app.Esperar("o terminal", Tipo::kFim);
  webview::Focar(pagina, true);
  app.Tirar(Tipo::kEditor);
  app.Avaliar(pagina, "t.blur(); t.focus(); 0");
  app.Esperar("o terminal com o foco", Tipo::kEditor, [](const Evento& e) { return e.marca; });
  // Até a primeira pintura do documento, o Chromium descarta as teclas sem a página as ver, e o
  // atalho que ninguém usou é do motor.
  const auto pintou = [&] {
    return app.Avaliar(pagina, "performance.getEntriesByName('first-contentful-paint').length");
  };
  for (int i = 0; i < 100 && pintou() != "1"; i++) {
    std::this_thread::sleep_for(std::chrono::milliseconds(50));
  }
  Igual(pintou(), "1", "a primeira pintura do terminal");
  const auto atalho = [&](int codigo, int modificadoras) {
    app.Avaliar(pagina, "lido()");
    teclar(codigo, modificadoras);
    std::this_thread::sleep_for(std::chrono::milliseconds(200));
    return app.Avaliar(pagina, "lido()");
  };
  constexpr int kCtrl = 0x1000;
  constexpr int kComando = 0x10000;
  host_area_de_transferencia_escrever(reinterpret_cast<const uint8_t*>("de fora"), 7);
  Igual(atalho(31, kCtrl), R"("ctrl+c")", "Ctrl+C num terminal é a tecla");
  Igual(DaAreaDeTransferencia(), "de fora", "e não copia");
  Igual(atalho(50, kComando), R"("cmd+v,paste:de fora")", "Cmd+V num terminal cola");
  Igual(atalho(31, kComando), R"("cmd+c,copy")", "Cmd+C num terminal copia");
  Igual(DaAreaDeTransferencia(), "do terminal", "o que o terminal copiou");
  host_area_de_transferencia_escrever(nullptr, 0);
  Igual(atalho(52, kComando), R"("cmd+x,cut")", "Cmd+X num terminal corta");
  Igual(DaAreaDeTransferencia(), "do terminal", "o que o terminal cortou");
  atalho(29, kComando);
  Igual(app.Avaliar(pagina, "t.selectionEnd - t.selectionStart"), "3", "Cmd+A seleciona tudo");
  app.Avaliar(pagina, "t.value = ''; t.focus(); 0");
  webview::Escrever(pagina, u"desfeito");
  Igual(atalho(54, kComando), R"("cmd+z")", "Cmd+Z chega com o Comando");
  Igual(app.Avaliar(pagina, "t.value"), R"("")", "e desfaz");
  Igual(atalho(54, kComando | 0x1), R"("cmd+z")", "Cmd+Shift+Z chega com o Comando");
  Igual(app.Avaliar(pagina, "t.value"), R"("desfeito")", "e refaz");

  // Uma mensagem que a página manda ao sair é da origem dela, e não da que entra no lugar.
  webview::ConfigurarRegras(pagina, {{u"ponte", SoDe(u"*")}}, {});
  // Uma mensagem atrás da outra, para haver uma a caminho na troca, no quadro principal e num
  // iframe.
  const std::string falar =
      "const canal = new MessageChannel(); canal.port1.onmessage = () => { "
      "ponte.postMessage('adeus'); canal.port2.postMessage(0); }; canal.port2.postMessage(0); ";
  app.servido["https://a.invalid/falante"] = {
      "text/html",
      "<!doctype html><script>" + falar +
          "setTimeout(() => { location.href = 'https://b.invalid/'; }, 20)</script>",
      200,
      {}};
  app.servido["https://a.invalid/com-quadro"] = {
      "text/html",
      "<!doctype html><title>q</title><iframe src='falante' onload=\"window.cargas = "
      "(window.cargas "
      "|| 0) + 1\"></iframe>",
      200,
      {}};
  for (const std::u16string& endereco : {std::u16string(u"https://a.invalid/falante"),
                                         std::u16string(u"https://a.invalid/com-quadro")}) {
    int chegaram = 0;
    int trocadas = 0;
    for (int i = 0; i < 8; i++) {
      app.Tirar(Tipo::kFim);
      webview::Carregar(pagina, endereco);
      app.Esperar("a página que fala", Tipo::kFim);
      std::this_thread::sleep_for(std::chrono::milliseconds(150));
      app.Avaliar(pagina, "0");
      for (const Evento& e : app.Tirar(Tipo::kMensagem)) {
        if (!Diz(e, "adeus")) continue;
        chegaram++;
        if (Utf8(e.textos[1]) != "https://a.invalid") trocadas++;
      }
    }
    Conferir(chegaram > 0 && trocadas == 0, "a mensagem de quem sai tem a origem de quem sai, em " +
                                                Utf8(endereco) + " (" + std::to_string(chegaram) +
                                                " chegaram, " + std::to_string(trocadas) +
                                                " com a de quem entra)");
  }

  // Outra página, com outros ajustes, no mesmo processo auxiliar.
  const int outra = webview::NovaPagina();
  webview::Ajustar(outra, {.javascript = true, .armazenamento = false});
  webview::Dimensionar(outra, largura, altura, densidade, 60);
  webview::Carregar(outra, u"https://b.invalid/");
  app.Esperar("a outra página", Tipo::kFim);
  Igual(app.Avaliar(outra, "String(localStorage)"), R"("null")", "o armazenamento desligado");
  app.Avaliar(outra,
              "document.body.innerHTML = ['5px', '8px', '20px'].map((t) => "
              "`<span style=\"font-size:${t}\">letra</span>`).join('<br>'); 0");
  const std::string iguais =
      "(([a, b, c]) => [a === b, b === c].join())"
      "([...document.querySelectorAll('span')].map((s) => s.offsetWidth))";
  Igual(app.Avaliar(outra, iguais), R"("true,false")", "a menor letra do Android");
  webview::DefinirMenorLetra(20);
  std::this_thread::sleep_for(std::chrono::milliseconds(300));
  Igual(app.Avaliar(outra, iguais), R"("true,true")", "a menor letra que o app pede");
  webview::DefinirMenorLetra(webview::kMenorLetra);
  webview::Fechar(outra);
  app.Esperar("a outra página fechada", Tipo::kFechada);

  // Uma carga que falha.
  app.Tirar(Tipo::kErro);
  webview::Carregar(pagina, u"https://a.invalid/nao-servida");
  const Evento erro = app.Esperar("o erro da página", Tipo::kErro);
  Conferir(erro.marca && Utf8(erro.textos[0]) == "https://a.invalid/nao-servida",
           "o erro é do documento principal");

  // Parada, a página não desenha.
  webview::Carregar(pagina, u"https://b.invalid/");
  app.Esperar("a página b de novo", Tipo::kFim);
  std::this_thread::sleep_for(std::chrono::seconds(2));
  const uint64_t antes = host_hospedeiro_quadros_entregues();
  std::printf("parado\n");
  std::fflush(stdout);
  std::this_thread::sleep_for(std::chrono::seconds(5));
  std::printf("fim do repouso\n");
  std::fflush(stdout);
  // Quem mede de fora avisa que leu, para o encerramento ficar fora da medida.
  std::getchar();
  Conferir(host_hospedeiro_quadros_entregues() == antes, "parada, a página não entrega quadro");

  Encerrar(app, pagina);
}

// O app aberto de novo com o perfil de antes: o que a página guardou continua lá. Fica aberto até
// quem roda mandar uma linha, ou matar o processo.
void Reabrir() {
  App app;
  app.servido["https://a.invalid/"] = {
      "text/html", "<!doctype html><title>de novo</title>", 200, {}};
  const int pagina = webview::NovaPagina();
  webview::Ajustar(pagina, {.javascript = true, .armazenamento = true});
  webview::Carregar(pagina, u"https://a.invalid/");
  app.Esperar("a página de novo", Tipo::kFim);
  Igual(app.Avaliar(pagina, "[localStorage.x, document.cookie].join()"),
        R"("segredo-guardado,x=segredo-do-cookie")", "o que a página guardou, depois de reabrir");
  std::printf("pronto\n");
  std::fflush(stdout);
  std::getchar();
  Encerrar(app, pagina);
}

// Fecha logo depois de a página carregar e responder a um script, com o primeiro quadro dela ainda
// a caminho na GPU.
void FecharAoCarregar() {
  App app;
  app.servido["https://a.invalid/"] = {"text/html", "<!doctype html><title>breve</title>", 200, {}};
  const int pagina = webview::NovaPagina();
  webview::Ajustar(pagina, {.javascript = true, .armazenamento = true});
  webview::Carregar(pagina, u"https://a.invalid/");
  app.Esperar("a página breve", Tipo::kFim);
  Igual(app.Avaliar(pagina, "document.title"), R"("breve")", "a página breve");
  Encerrar(app, pagina);
}

}  // namespace

int main(int argc, char** argv) {
  if (argc != 6 && argc != 7) {
    std::fprintf(stderr,
                 "uso: teste-da-pagina PASTA_DO_CEF PASTA_DE_DADOS IMAGEM PORTA ESCALA "
                 "[reabrir|fechar]\n");
    return 2;
  }
  std::setvbuf(stdout, nullptr, _IOLBF, 0);
  char erro[512];
  if (host_hospedeiro_iniciar(HOST_MODO_JANELA_DE_TESTE, erro, sizeof(erro)) != 0) {
    std::fprintf(stderr, "teste-da-pagina: %s\n", erro);
    return 2;
  }
  host_sintetizar_escala(std::atof(argv[5]));
  std::thread(RodarVigia).detach();
  std::thread([argc, argv] {
    const int32_t falha =
        webview::Iniciar({.pasta_do_cef = argv[1],
                          .biblioteca_do_cef = std::string(argv[1]) + webview::kBibliotecaDoCef,
                          .pasta_de_dados = argv[2],
                          .agente = "Agente de Teste Chrome/158.0.0.0",
                          .idiomas = "pt-BR,en",
                          .de_teste = true});
    Conferir(falha == 0, "o motor começou");
    const std::string modo = argc == 7 ? argv[6] : "";
    if (modo == "reabrir") {
      Reabrir();
    } else if (modo == "fechar") {
      FecharAoCarregar();
    } else {
      Roteiro(argv[3], argv[4]);
    }
    std::fflush(stdout);
    _exit(falhas == 0 ? 0 : 1);
  }).detach();
  host_hospedeiro_executar();
}
