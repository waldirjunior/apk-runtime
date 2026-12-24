// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// As requisições das páginas à espera do app: cada uma é respondida por ele, com o corpo em partes,
// ou falha. Nenhuma vai à rede.

#ifndef GLUE_CEF_REQUISICOES_H_
#define GLUE_CEF_REQUISICOES_H_

#include <condition_variable>
#include <cstdint>
#include <deque>
#include <mutex>
#include <optional>
#include <vector>

#include "include/cef_resource_handler.h"
#include "motor.h"

namespace webview {

class Requisicao : public CefResourceHandler {
 public:
  // O pedido vira evento quando o CEF abre a requisição.
  Requisicao(int32_t pagina, bool principal, bool gesto, bool da_pagina)
      : pagina_(pagina), principal_(principal), gesto_(gesto), da_pagina_(da_pagina) {}
  ~Requisicao() override;

  bool Open(CefRefPtr<CefRequest> pedido, bool& tratada, CefRefPtr<CefCallback> continuar) override;
  void GetResponseHeaders(CefRefPtr<CefResponse> resposta, int64_t& tamanho,
                          CefString& redirecionamento) override;
  bool Read(void* destino, int cabem, int& lidos,
            CefRefPtr<CefResourceReadCallback> continuar) override;
  void Cancel() override;

  void Responder(Resposta resposta);
  void Recusar(int32_t erro);
  bool EntregarCorpo(const uint8_t* dados, size_t tamanho);
  void FimDoCorpo(bool com_erro);

  // A requisição viva com o id, ou nula.
  static CefRefPtr<Requisicao> Viva(int64_t id);

 private:
  // O que já foi entregue e a página ainda não leu; com mais que isso, quem entrega espera.
  static constexpr size_t kMaximoNaoLido = 1024 * 1024;

  // Deixa o CEF seguir com o que foi guardado.
  void Continuar();
  int Copiar(void* destino, int cabem);
  // Acabou, lida ou cancelada: a fila a solta.
  void Largar();

  const int32_t pagina_;
  const bool principal_;
  const bool gesto_;
  const bool da_pagina_;
  int64_t id_ = 0;

  std::mutex trava_;
  std::condition_variable leu_;
  CefRefPtr<CefCallback> abrir_;
  std::optional<Resposta> resposta_;
  int32_t recusa_ = 0;
  std::deque<std::vector<uint8_t>> partes_;
  size_t lido_da_primeira_ = 0;
  size_t nao_lido_ = 0;
  bool fim_ = false;
  bool erro_ = false;
  bool cancelada_ = false;
  // A leitura que o CEF deixou à espera de mais corpo.
  void* destino_ = nullptr;
  int cabem_ = 0;
  CefRefPtr<CefResourceReadCallback> leitura_;

  IMPLEMENT_REFCOUNTING(Requisicao);
};

// Os cabeçalhos de um pedido como {nome, valor, nome, valor...}.
std::vector<std::u16string> CabecalhosDoPedido(CefRefPtr<CefRequest> pedido);

// Põe um evento na fila do motor.
void Publicar(Evento evento);

}  // namespace webview

#endif  // GLUE_CEF_REQUISICOES_H_
