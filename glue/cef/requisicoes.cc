// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "requisicoes.h"

#include <algorithm>
#include <cstring>
#include <map>
#include <utility>

namespace webview {
namespace {

struct Vivas {
  std::mutex trava;
  std::map<int64_t, Requisicao*> por_id;
  int64_t proximo = 1;
};

Vivas& DoProcesso() {
  static Vivas* vivas = new Vivas;
  return *vivas;
}

}  // namespace

std::vector<std::u16string> CabecalhosDoPedido(CefRefPtr<CefRequest> pedido) {
  CefRequest::HeaderMap mapa;
  pedido->GetHeaderMap(mapa);
  std::vector<std::u16string> textos;
  for (const auto& [nome, valor] : mapa) {
    textos.push_back(nome.ToString16());
    textos.push_back(valor.ToString16());
  }
  return textos;
}

CefRefPtr<Requisicao> Requisicao::Viva(int64_t id) {
  Vivas& vivas = DoProcesso();
  std::lock_guard guarda(vivas.trava);
  const auto achada = vivas.por_id.find(id);
  return achada == vivas.por_id.end() ? nullptr : CefRefPtr<Requisicao>(achada->second);
}

Requisicao::~Requisicao() = default;

bool Requisicao::Open(CefRefPtr<CefRequest> pedido, bool& tratada,
                      CefRefPtr<CefCallback> continuar) {
  tratada = false;
  {
    std::lock_guard guarda(trava_);
    abrir_ = continuar;
  }
  {
    Vivas& vivas = DoProcesso();
    std::lock_guard guarda(vivas.trava);
    id_ = vivas.proximo++;
    // A fila segura a requisição até ela ser lida inteira ou cancelada.
    AddRef();
    vivas.por_id[id_] = this;
  }
  Evento evento{Tipo::kRequisicao};
  evento.pagina = pagina_;
  evento.id = id_;
  evento.numero = (gesto_ ? 1 : 0) + (da_pagina_ ? 2 : 0);
  evento.marca = principal_;
  evento.textos = CabecalhosDoPedido(pedido);
  evento.textos.insert(evento.textos.begin(),
                       {pedido->GetURL().ToString16(), pedido->GetMethod().ToString16()});
  Publicar(std::move(evento));
  return true;
}

void Requisicao::Responder(Resposta resposta) {
  {
    std::lock_guard guarda(trava_);
    resposta_ = std::move(resposta);
  }
  Continuar();
}

void Requisicao::Recusar(int32_t erro) {
  {
    std::lock_guard guarda(trava_);
    recusa_ = erro;
    fim_ = true;
  }
  Continuar();
}

void Requisicao::Continuar() {
  CefRefPtr<CefCallback> abrir;
  {
    std::lock_guard guarda(trava_);
    abrir.swap(abrir_);
  }
  if (abrir) abrir->Continue();
}

void Requisicao::GetResponseHeaders(CefRefPtr<CefResponse> resposta, int64_t& tamanho,
                                    CefString& /*redirecionamento*/) {
  std::lock_guard guarda(trava_);
  tamanho = -1;
  if (!resposta_) {
    resposta->SetError(static_cast<cef_errorcode_t>(recusa_));
    return;
  }
  resposta->SetStatus(resposta_->status);
  resposta->SetStatusText(resposta_->motivo);
  resposta->SetMimeType(resposta_->tipo);
  if (!resposta_->codificacao.empty()) resposta->SetCharset(resposta_->codificacao);
  CefResponse::HeaderMap mapa;
  for (const auto& [nome, valor] : resposta_->cabecalhos) mapa.emplace(nome, valor);
  // O tipo da resposta do app vale sobre o cabeçalho, como no WebView do Android.
  std::erase_if(mapa, [](const auto& par) {
    std::string nome = par.first;
    std::transform(nome.begin(), nome.end(), nome.begin(), ::tolower);
    return nome == "content-type";
  });
  if (!resposta_->tipo.empty()) {
    std::string tipo = resposta_->tipo;
    if (!resposta_->codificacao.empty()) tipo += "; charset=" + resposta_->codificacao;
    mapa.emplace("Content-Type", tipo);
  }
  resposta->SetHeaderMap(mapa);
}

int Requisicao::Copiar(void* destino, int cabem) {
  int copiados = 0;
  while (copiados < cabem && !partes_.empty()) {
    const std::vector<uint8_t>& parte = partes_.front();
    const size_t agora =
        std::min(static_cast<size_t>(cabem - copiados), parte.size() - lido_da_primeira_);
    std::memcpy(static_cast<uint8_t*>(destino) + copiados, parte.data() + lido_da_primeira_, agora);
    copiados += static_cast<int>(agora);
    lido_da_primeira_ += agora;
    if (lido_da_primeira_ == parte.size()) {
      partes_.pop_front();
      lido_da_primeira_ = 0;
    }
  }
  nao_lido_ -= static_cast<size_t>(copiados);
  if (copiados > 0) leu_.notify_all();
  return copiados;
}

bool Requisicao::Read(void* destino, int cabem, int& lidos,
                      CefRefPtr<CefResourceReadCallback> continuar) {
  {
    std::lock_guard guarda(trava_);
    lidos = Copiar(destino, cabem);
    if (lidos > 0) return true;
    if (!fim_ && !cancelada_) {
      destino_ = destino;
      cabem_ = cabem;
      leitura_ = continuar;
      return true;
    }
    lidos = erro_ ? static_cast<int>(ERR_FAILED) : 0;
  }
  Largar();
  return false;
}

bool Requisicao::EntregarCorpo(const uint8_t* dados, size_t tamanho) {
  CefRefPtr<CefResourceReadCallback> leitura;
  int lidos = 0;
  {
    std::unique_lock guarda(trava_);
    leu_.wait(guarda, [this] { return cancelada_ || nao_lido_ < kMaximoNaoLido; });
    if (cancelada_) return false;
    if (tamanho == 0) return true;
    partes_.emplace_back(dados, dados + tamanho);
    nao_lido_ += tamanho;
    if (leitura_) {
      leitura.swap(leitura_);
      lidos = Copiar(destino_, cabem_);
    }
  }
  if (leitura) leitura->Continue(lidos);
  return true;
}

void Requisicao::FimDoCorpo(bool com_erro) {
  CefRefPtr<CefResourceReadCallback> leitura;
  {
    std::lock_guard guarda(trava_);
    fim_ = true;
    erro_ = com_erro;
    leitura.swap(leitura_);
  }
  if (leitura) leitura->Continue(com_erro ? static_cast<int>(ERR_FAILED) : 0);
}

void Requisicao::Cancel() {
  {
    std::lock_guard guarda(trava_);
    cancelada_ = true;
    abrir_ = nullptr;
    leitura_ = nullptr;
    leu_.notify_all();
  }
  Largar();
}

void Requisicao::Largar() {
  Vivas& vivas = DoProcesso();
  {
    std::lock_guard guarda(vivas.trava);
    if (vivas.por_id.erase(id_) == 0) return;
  }
  Release();
}

void Responder(int64_t requisicao, Resposta resposta) {
  if (CefRefPtr<Requisicao> viva = Requisicao::Viva(requisicao)) {
    viva->Responder(std::move(resposta));
  }
}

bool EntregarCorpo(int64_t requisicao, const uint8_t* dados, size_t tamanho) {
  CefRefPtr<Requisicao> viva = Requisicao::Viva(requisicao);
  return viva && viva->EntregarCorpo(dados, tamanho);
}

void FimDoCorpo(int64_t requisicao, bool com_erro) {
  if (CefRefPtr<Requisicao> viva = Requisicao::Viva(requisicao)) viva->FimDoCorpo(com_erro);
}

void NaoInterceptar(int64_t requisicao, int32_t erro) {
  if (CefRefPtr<Requisicao> viva = Requisicao::Viva(requisicao)) viva->Recusar(erro);
}

}  // namespace webview
