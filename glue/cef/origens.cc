// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "origens.h"

#include <algorithm>
#include <cctype>
#include <charconv>

namespace webview {
namespace {

constexpr std::string_view kSubdominios = "*.";

std::string Minusculas(std::string_view texto) {
  std::string saida(texto);
  std::transform(saida.begin(), saida.end(), saida.begin(),
                 [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
  return saida;
}

int PortaPadrao(std::string_view esquema) {
  if (esquema == "https" || esquema == "wss") return 443;
  if (esquema == "http" || esquema == "ws") return 80;
  return -1;
}

bool DeRede(std::string_view esquema) { return PortaPadrao(esquema) != -1; }

bool EsquemaValido(std::string_view esquema) {
  return !esquema.empty() && std::isalpha(static_cast<unsigned char>(esquema[0])) &&
         std::all_of(esquema.begin(), esquema.end(), [](unsigned char c) {
           return std::isalnum(c) || c == '+' || c == '-' || c == '.';
         });
}

// Separa o esquema e o que vem até o primeiro "/", "?" ou "#" depois de "://".
bool Separar(std::string_view texto, std::string* esquema, std::string_view* autoridade) {
  const size_t meio = texto.find("://");
  if (meio == std::string_view::npos || !EsquemaValido(texto.substr(0, meio))) return false;
  *esquema = Minusculas(texto.substr(0, meio));
  std::string_view resto = texto.substr(meio + 3);
  *autoridade = resto.substr(0, resto.find_first_of("/?#"));
  return true;
}

bool LerAutoridade(std::string_view autoridade, Origem* origem) {
  autoridade = autoridade.substr(autoridade.rfind('@') + 1);
  std::string_view hospedeiro = autoridade;
  std::string_view porta;
  const size_t fim_do_ipv6 = autoridade.rfind(']');
  const size_t dois_pontos = autoridade.rfind(':');
  if (dois_pontos != std::string_view::npos &&
      (fim_do_ipv6 == std::string_view::npos || dois_pontos > fim_do_ipv6)) {
    hospedeiro = autoridade.substr(0, dois_pontos);
    porta = autoridade.substr(dois_pontos + 1);
    int numero = 0;
    const auto [fim, erro] = std::from_chars(porta.data(), porta.data() + porta.size(), numero);
    if (erro != std::errc() || fim != porta.data() + porta.size() || numero < 0 || numero > 65535) {
      return false;
    }
    origem->porta = numero;
  } else {
    origem->porta = PortaPadrao(origem->esquema);
  }
  origem->hospedeiro = Minusculas(hospedeiro);
  return !origem->hospedeiro.empty();
}

bool Combina(const std::string& regra, const Origem& origem) {
  Origem pedida;
  std::string_view autoridade;
  if (!Separar(regra, &pedida.esquema, &autoridade) || pedida.esquema != origem.esquema) {
    return false;
  }
  if (autoridade.empty()) return !DeRede(pedida.esquema);
  if (!LerAutoridade(autoridade, &pedida) || pedida.porta != origem.porta) return false;
  if (pedida.hospedeiro.starts_with(kSubdominios)) {
    const std::string_view sufixo = std::string_view(pedida.hospedeiro).substr(1);
    return origem.hospedeiro.size() > sufixo.size() && origem.hospedeiro.ends_with(sufixo);
  }
  return pedida.hospedeiro == origem.hospedeiro;
}

}  // namespace

bool LerOrigem(std::string_view texto, Origem* origem) {
  std::string_view autoridade;
  return Separar(texto, &origem->esquema, &autoridade) && LerAutoridade(autoridade, origem);
}

std::string OrigemDoEndereco(std::string_view endereco) {
  Origem origem;
  if (!LerOrigem(endereco, &origem) || !DeRede(origem.esquema)) return std::string(kOrigemOpaca);
  std::string texto = origem.esquema + "://" + origem.hospedeiro;
  if (origem.porta != PortaPadrao(origem.esquema)) texto += ":" + std::to_string(origem.porta);
  return texto;
}

bool RegraValida(std::string_view regra) {
  if (regra == "*") return true;
  Origem origem;
  std::string_view autoridade;
  if (!Separar(regra, &origem.esquema, &autoridade)) return false;
  // Uma regra é uma origem: sem caminho, usuário nem consulta.
  if (regra.size() != origem.esquema.size() + 3 + autoridade.size()) return false;
  if (autoridade.empty()) return !DeRede(origem.esquema);
  if (autoridade.find('@') != std::string_view::npos || !DeRede(origem.esquema) ||
      !LerAutoridade(autoridade, &origem)) {
    return false;
  }
  std::string_view hospedeiro = origem.hospedeiro;
  if (hospedeiro.starts_with(kSubdominios)) hospedeiro.remove_prefix(kSubdominios.size());
  return !hospedeiro.empty() && hospedeiro.find('*') == std::string_view::npos;
}

bool Aceita(const std::vector<std::string>& regras, std::string_view origem) {
  Origem lida;
  const bool de_rede = LerOrigem(origem, &lida);
  return std::any_of(regras.begin(), regras.end(), [&](const std::string& regra) {
    return regra == "*" || (de_rede && Combina(regra, lida));
  });
}

}  // namespace webview
