// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O motor das páginas dos WebViews (Degrau 4; ADR 0022): o CEF dentro do processo do app, com a
// página num processo auxiliar. Inicia no primeiro WebView e roda na thread principal do processo,
// no lugar do laço do hospedeiro. Os pedidos vêm de qualquer thread e não esperam; o que acontece
// nas páginas sai numa fila de eventos, que uma thread só esvazia.
//
// Nada da página vai à rede: toda requisição vira um evento, e só o que o app responde chega à
// página. As posições e os tamanhos são em pixels da janela do app; os textos, em UTF-16, como os
// do Java.

#ifndef GLUE_CEF_MOTOR_H_
#define GLUE_CEF_MOTOR_H_

#include <host/paginas.h>

#include <cstddef>
#include <cstdint>
#include <string>
#include <utility>
#include <vector>

namespace webview {

// Os números são os que o provider (Kotlin) usa.
enum class Tipo : int32_t {
  // O motor não iniciou: textos = {motivo}. Nenhum outro evento vem.
  kFalha = 0,
  // O documento principal novo entrou, antes de qualquer script dele: textos = {endereço}.
  kInicio = 1,
  // O documento principal terminou de carregar: numero = status HTTP; textos = {endereço}.
  kFim = 2,
  // Uma carga falhou: numero = código do Chromium; marca = quadro principal; textos = {endereço,
  // descrição}.
  kErro = 3,
  // marca = carregando; numero = 1 se dá para voltar, mais 2 se dá para avançar.
  kCarregando = 4,
  // numero = 0 a 100.
  kProgresso = 5,
  // textos = {título}
  kTitulo = 6,
  // O endereço do quadro principal mudou: marca = recarga; textos = {endereço}.
  kEndereco = 7,
  // A página pede um recurso, e o app responde a requisição id: marca = documento do quadro
  // principal; numero = 1 se veio de um gesto, mais 2 se é uma navegação que a página começou, e
  // não o app nem o histórico; textos = {endereço, método, nome, valor, nome, valor...}.
  kRequisicao = 8,
  // A página quer navegar, e o app decide a navegação id: marca = quadro principal; numero = 1 se
  // veio de um gesto; textos = {endereço, método, nome, valor...}. Com id 0, o esquema não é da
  // página, e ela já não navega.
  kNavegacao = 9,
  // Um objeto de mensagem recebeu um texto: marca = quadro principal; textos = {objeto, origem,
  // texto, remetente}. A resposta vai ao remetente.
  kMensagem = 10,
  // O resultado do script id: textos = {JSON}.
  kResultado = 11,
  // numero = gravidade do CEF; id = linha; textos = {mensagem, fonte}.
  kConsole = 12,
  // A página pediu uma janela, que não abre: marca = veio de um gesto; textos = {endereço}.
  kJanela = 13,
  // A página pediu um download, que não acontece: numero = tamanho, ou -1; textos = {endereço,
  // disposição, tipo}.
  kDownload = 14,
  // O processo da página acabou, e a página com ele: marca = caiu, e não foi encerrado.
  kProcessoAcabou = 15,
  // O elemento com o foco na página mudou: marca = aceita texto.
  kEditor = 16,
  // A rolagem do documento principal: numero = x, id = y; textos = {largura, altura} do que rola.
  // Tudo em pixels.
  kRolagem = 17,
  // A página pedida para fechar fechou.
  kFechada = 18,
  // O resultado do pedido de cookies id, sem página: textos = {os cookies} ou numero = quantos
  // saíram.
  kCookies = 19,
};

struct Evento {
  Tipo tipo;
  int32_t pagina = 0;
  int64_t id = 0;
  int64_t numero = 0;
  bool marca = false;
  std::vector<std::u16string> textos = {};
};

// O caminho da biblioteca do CEF na pasta do CEF.
inline constexpr char kBibliotecaDoCef[] =
    "/Chromium Embedded Framework.framework/Chromium Embedded Framework";

struct Configuracao {
  // A pasta do hospedeiro com o framework do CEF, o auxiliar e o Info.plist deles.
  std::string pasta_do_cef;
  // A biblioteca dentro do framework, como o processo a vê: no do app, com a libc de fachada, o
  // caminho é do Android.
  std::string biblioteca_do_cef;
  // A pasta do hospedeiro, da Instalação, para o que o CEF grava.
  std::string pasta_de_dados;
  // O User-Agent das páginas e os idiomas do app ("pt-BR,en").
  std::string agente;
  std::string idiomas;
  // Só dos testes, que desligam o motor e têm prazo próprio: sem o vigia do Chrome, que mata o
  // processo se o encerramento passar de 10 s. Com o disco ocupado, gravar o perfil pode passar.
  bool de_teste = false;
};

// Inicia o motor, uma vez no processo. Devolve 0 ou o errno do Android (ENOTSUP sem o laço do
// sistema).
int32_t Iniciar(const Configuracao& configuracao);
// Espera o próximo evento; falso depois que o motor encerrou.
bool EsperarEvento(Evento* evento);
// Fecha as páginas e desliga o motor, que não volta no mesmo processo. O laço do hospedeiro
// continua.
void Encerrar();

// O que vale para a página desde a criação dela, na primeira carga.
struct Ajustes {
  bool javascript = false;
  bool armazenamento = false;
};

struct Regras {
  // O nome do objeto de mensagem ou o script de início.
  std::u16string conteudo;
  std::vector<std::u16string> origens;
};

// Uma página nova. Ela só ganha navegador na primeira carga, com os ajustes e as regras daquela
// hora.
int32_t NovaPagina();
void Fechar(int32_t pagina);
void Ajustar(int32_t pagina, const Ajustes& ajustes);
void Dimensionar(int32_t pagina, int32_t largura, int32_t altura, uint32_t densidade_dpi,
                 int32_t quadros_por_segundo);
// O lugar da página na janela, ou nulo para escondê-la.
void PorNoLugar(int32_t pagina, const host_lugar_da_pagina* lugar);
// Os objetos de mensagem e os scripts de início dos próximos documentos.
void ConfigurarRegras(int32_t pagina, std::vector<Regras> objetos, std::vector<Regras> scripts);
void Carregar(int32_t pagina, std::u16string endereco);
// Roda o script no quadro principal; o resultado vem num evento com o id.
void Avaliar(int32_t pagina, int32_t id, std::u16string script);
void ResponderMensagem(int32_t pagina, std::u16string objeto, std::u16string remetente,
                       std::u16string texto);
void Voltar(int32_t pagina);
void Avancar(int32_t pagina);
void Recarregar(int32_t pagina);
void Parar(int32_t pagina);
void LimparHistorico(int32_t pagina);
void LimparCache(int32_t pagina);
void DefinirAgente(int32_t pagina, std::string agente);
// O que a página lê em prefers-color-scheme; claro, até alguém dizer.
void PreferirEscuro(int32_t pagina, bool escuro);
// Uma página pausada não desenha, e sabe disso. A que só está fora da tela, ou numa janela toda
// coberta, continua visível para ela mesma, como no WebView do Android, e desenha devagar.
void Mostrar(int32_t pagina, bool visivel);
void Focar(int32_t pagina, bool foco);

// Os cookies, de todas as páginas. O resultado vem num evento com o id do pedido.
void LerCookies(int64_t pedido, std::u16string endereco);
void ApagarCookies(int64_t pedido);
// Grava no disco os cookies que ainda estão só na memória; o fim vem em kCookies.
void EsvaziarCookies(int64_t pedido);
// Os cookies que um quadro ou recurso de outro site grava e recebe. Recusados no início.
void AceitarCookiesDeTerceiros(bool aceitar);
// O menor tamanho de letra de todas as páginas, em pontos. O do início é o do WebView do Android.
inline constexpr int32_t kMenorLetra = 8;
void DefinirMenorLetra(int32_t pontos);

// A entrada. A ação do toque é AMOTION_EVENT_ACTION_*, a da tecla, AKEY_EVENT_ACTION_*.
struct Toque {
  int32_t acao;
  float x;
  float y;
};
void Tocar(int32_t pagina, const Toque& toque);
void Rolar(int32_t pagina, float x, float y, float delta_x, float delta_y);
struct Tecla {
  int32_t acao;
  int32_t codigo;
  int32_t modificadoras;
  int32_t repeticao;
  char16_t caractere;
};
void Teclar(int32_t pagina, const Tecla& tecla);
void Escrever(int32_t pagina, std::u16string texto);

// A resposta do app a uma requisição.
struct Resposta {
  int32_t status = 200;
  std::string motivo;
  std::string tipo;
  std::string codificacao;
  std::vector<std::pair<std::string, std::string>> cabecalhos;
};
// Responde a requisição; o corpo vem depois, em partes, até FimDoCorpo.
void Responder(int64_t requisicao, Resposta resposta);
// Uma parte do corpo. Espera a página ler o que já foi entregue; falso se ela desistiu da
// requisição.
bool EntregarCorpo(int64_t requisicao, const uint8_t* dados, size_t tamanho);
void FimDoCorpo(int64_t requisicao, bool com_erro);
// O app não intercepta a requisição, e ela falha com o erro do Chromium: nada vai à rede.
void NaoInterceptar(int64_t requisicao, int32_t erro);
void DecidirNavegacao(int64_t navegacao, bool cancelar);

}  // namespace webview

#endif  // GLUE_CEF_MOTOR_H_
