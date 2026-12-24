// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Conta o que um processo tenta na rede, para o teste do motor das páginas (scripts/teste_cef.py):
// entra pelo DYLD_INSERT_LIBRARIES e anota, no arquivo de CONTADOR_DA_REDE, cada conexão e cada
// envio a um endereço IP e cada consulta de nome, que no macOS passa pelo soquete do mDNSResponder.
// O connect de um soquete UDP não manda nada, só escolhe a rota, e sai como "rota"; o envio por ele
// conta. A chamada segue para o sistema.

#include <arpa/inet.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

static void Anotar(const char* funcao, const char* destino) {
  const char* arquivo = getenv("CONTADOR_DA_REDE");
  if (arquivo == NULL) return;
  char linha[512];
  const int tamanho = snprintf(linha, sizeof(linha), "%s %s\n", funcao, destino);
  const int descritor = open(arquivo, O_WRONLY | O_CREAT | O_APPEND, 0600);
  if (descritor < 0) return;
  (void)write(descritor, linha, (size_t)tamanho);
  close(descritor);
}

static void AnotarEndereco(const char* funcao, const struct sockaddr* endereco) {
  if (endereco == NULL) return;
  char texto[INET6_ADDRSTRLEN] = "";
  char destino[INET6_ADDRSTRLEN + 8];
  if (endereco->sa_family == AF_INET) {
    const struct sockaddr_in* v4 = (const struct sockaddr_in*)endereco;
    inet_ntop(AF_INET, &v4->sin_addr, texto, sizeof(texto));
    snprintf(destino, sizeof(destino), "%s:%d", texto, ntohs(v4->sin_port));
    Anotar(funcao, destino);
  } else if (endereco->sa_family == AF_INET6) {
    const struct sockaddr_in6* v6 = (const struct sockaddr_in6*)endereco;
    inet_ntop(AF_INET6, &v6->sin6_addr, texto, sizeof(texto));
    snprintf(destino, sizeof(destino), "%s:%d", texto, ntohs(v6->sin6_port));
    Anotar(funcao, destino);
  } else if (endereco->sa_family == AF_UNIX) {
    const struct sockaddr_un* local = (const struct sockaddr_un*)endereco;
    if (strstr(local->sun_path, "mDNSResponder") != NULL) Anotar(funcao, "mDNSResponder");
  }
}

// Diz ao teste que a contagem está valendo.
__attribute__((constructor)) static void Comecar(void) { Anotar("contando", ""); }

static int Udp(int descritor) {
  int tipo = 0;
  socklen_t tamanho = sizeof(tipo);
  return getsockopt(descritor, SOL_SOCKET, SO_TYPE, &tipo, &tamanho) == 0 && tipo == SOCK_DGRAM;
}

// O destino de um envio sem endereço é o do soquete.
static void AnotarEnvio(const char* funcao, int descritor, const struct sockaddr* endereco) {
  struct sockaddr_storage do_soquete;
  socklen_t tamanho = sizeof(do_soquete);
  if (endereco == NULL && Udp(descritor) &&
      getpeername(descritor, (struct sockaddr*)&do_soquete, &tamanho) == 0) {
    endereco = (const struct sockaddr*)&do_soquete;
  }
  AnotarEndereco(funcao, endereco);
}

static int Conectar(int descritor, const struct sockaddr* endereco, socklen_t tamanho) {
  AnotarEndereco(Udp(descritor) ? "rota" : "connect", endereco);
  return connect(descritor, endereco, tamanho);
}

static int ConectarX(int descritor, const sa_endpoints_t* pontas, sae_associd_t associacao,
                     unsigned int opcoes, const struct iovec* partes, unsigned int quantas,
                     size_t* enviados, sae_connid_t* conexao) {
  AnotarEndereco("connectx", pontas->sae_dstaddr);
  return connectx(descritor, pontas, associacao, opcoes, partes, quantas, enviados, conexao);
}

static ssize_t EnviarPara(int descritor, const void* dados, size_t quantos, int opcoes,
                          const struct sockaddr* endereco, socklen_t tamanho) {
  AnotarEnvio("sendto", descritor, endereco);
  return sendto(descritor, dados, quantos, opcoes, endereco, tamanho);
}

static ssize_t Enviar(int descritor, const void* dados, size_t quantos, int opcoes) {
  AnotarEnvio("send", descritor, NULL);
  return send(descritor, dados, quantos, opcoes);
}

static ssize_t EnviarMensagem(int descritor, const struct msghdr* mensagem, int opcoes) {
  AnotarEnvio("sendmsg", descritor, mensagem->msg_name);
  return sendmsg(descritor, mensagem, opcoes);
}

static ssize_t Escrever(int descritor, const void* dados, size_t quantos) {
  AnotarEnvio("write", descritor, NULL);
  return write(descritor, dados, quantos);
}

static int Resolver(const char* nome, const char* servico, const struct addrinfo* pistas,
                    struct addrinfo** resultado) {
  Anotar("getaddrinfo", nome == NULL ? "(nulo)" : nome);
  return getaddrinfo(nome, servico, pistas, resultado);
}

#define TROCAR(nova, antiga)                                                 \
  __attribute__((used, section("__DATA,__interpose"))) static const struct { \
    const void* a;                                                           \
    const void* b;                                                           \
  } troca_de_##antiga = {(const void*)(nova), (const void*)(antiga)}

TROCAR(Conectar, connect);
TROCAR(ConectarX, connectx);
TROCAR(EnviarPara, sendto);
TROCAR(Enviar, send);
TROCAR(Escrever, write);
TROCAR(EnviarMensagem, sendmsg);
TROCAR(Resolver, getaddrinfo);
