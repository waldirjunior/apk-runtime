// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// As mensagens entre o processo do app (motor.cc) e o da página (renderizador.cc), pelo canal do
// CEF. Os argumentos de cada uma estão na ordem escrita ao lado do nome.

#ifndef GLUE_CEF_PROTOCOLO_H_
#define GLUE_CEF_PROTOCOLO_H_

namespace webview::protocolo {

// Do app para a página.

// configuração (dicionário abaixo)
inline constexpr char kConfigurar[] = "configurar";
// pedido, script: roda no quadro principal, e o resultado volta em kResultado.
inline constexpr char kAvaliar[] = "avaliar";
// documento, nome do objeto, texto: entrega o texto ao objeto daquele documento.
inline constexpr char kResponder[] = "responder";

// Da página para o app.

// o número do processo da página, uma vez em cada um
inline constexpr char kProcesso[] = "processo";
// versão da configuração recebida
inline constexpr char kConfigurado[] = "configurado";
// pedido, resultado em JSON
inline constexpr char kResultado[] = "resultado";
// documento, nome do objeto, origem dita pela página, texto
inline constexpr char kMensagem[] = "mensagem";
// texto, linha: o erro de um script do app, que ele recebe como o console da página
inline constexpr char kErroDeScript[] = "erro-de-script";
// se o elemento que ganhou o foco aceita texto
inline constexpr char kEditor[] = "editor";

// A configuração: um dicionário, que vai também na criação do navegador (extra_info).
inline constexpr char kVersao[] = "versao";
// Listas de dicionários com kNome ou kScript e as regras de origem.
inline constexpr char kObjetos[] = "objetos";
inline constexpr char kScripts[] = "scripts";
inline constexpr char kNome[] = "nome";
inline constexpr char kScript[] = "script";
inline constexpr char kOrigens[] = "origens";

}  // namespace webview::protocolo

#endif  // GLUE_CEF_PROTOCOLO_H_
