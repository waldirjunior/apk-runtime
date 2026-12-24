// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Sonda do teste de sandbox (D2.9): cada argumento "nome=valor" é uma operação que o processo do
// app faz ou não pode fazer, e a saída é uma linha por operação: "nome=valor: ok" ou o motivo da
// recusa.
//
//   sonda [--perfil ARQUIVO [CHAVE=VALOR...] --] [--exec PROGRAMA ARGUMENTOS... | OPERACAO...]
//
// --perfil aplica o perfil ao próprio processo antes das operações (sandbox_init_with_parameters, a
// mesma função que o Chromium usa nos auxiliares dele). O App Sandbox não passa por aqui: vem do
// direito com.apple.security.app-sandbox da assinatura, aplicado pelo sistema antes do main.

#include <Security/Security.h>
#include <arpa/inet.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <libkern/OSCacheControl.h>
#include <limits.h>
#include <mach/mach.h>
#include <net/route.h>
#include <netdb.h>
#include <pthread.h>
#include <servers/bootstrap.h>
#include <signal.h>
#include <spawn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

// O chaveiro de arquivo é obsoleto para a Apple desde o macOS 10.10 e é o único sem Team ID.
#pragma clang diagnostic ignored "-Wdeprecated-declarations"

extern char** environ;
int sandbox_init_with_parameters(const char* perfil, uint64_t sinalizadores,
                                 const char* const parametros[], char** erro);
int sandbox_check(pid_t pid, const char* operacao, int tipo, ...);

static char motivo[512];

static int Recusado(const char* chamada) {
  snprintf(motivo, sizeof(motivo), "%s: %s", chamada, strerror(errno));
  return 1;
}

// mov w0, #42; ret
static const uint32_t kCodigo[] = {0x52800540, 0xd65f03c0};
#define PAGINA 16384

static int Chamar(void* codigo) {
  sys_icache_invalidate(codigo, sizeof(kCodigo));
  if (((int (*)(void))codigo)() == 42) return 0;
  snprintf(motivo, sizeof(motivo), "o código devolveu outro valor");
  return 1;
}

static int Jit(const char* valor) {
  (void)valor;
  void* p = mmap(NULL, PAGINA, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANON | MAP_JIT,
                 -1, 0);
  if (p == MAP_FAILED) return Recusado("mmap MAP_JIT");
  pthread_jit_write_protect_np(0);
  memcpy(p, kCodigo, sizeof(kCodigo));
  pthread_jit_write_protect_np(1);
  return Chamar(p);
}

static int AnonimaExecutavel(const char* valor) {
  (void)valor;
  void* p = mmap(NULL, PAGINA, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
  if (p == MAP_FAILED) return Recusado("mmap");
  memcpy(p, kCodigo, sizeof(kCodigo));
  if (mprotect(p, PAGINA, PROT_READ | PROT_EXEC) != 0) return Recusado("mprotect RX");
  return Chamar(p);
}

// Uma .so do APK como o Android a mapeia: o texto direto do arquivo, sem assinatura.
static int ArquivoExecutavel(const char* caminho) {
  int fd = open(caminho, O_RDONLY);
  if (fd < 0) return Recusado("open");
  void* p = mmap(NULL, PAGINA, PROT_READ | PROT_EXEC, MAP_PRIVATE, fd, 0);
  if (p == MAP_FAILED) return Recusado("mmap RX do arquivo");
  return Chamar(p);
}

static int GravarCodigo(const char* caminho) {
  int fd = open(caminho, O_WRONLY | O_CREAT | O_TRUNC, 0644);
  if (fd < 0) return Recusado("open");
  int falhou = pwrite(fd, kCodigo, sizeof(kCodigo), 0) < 0 || ftruncate(fd, PAGINA) != 0;
  close(fd);
  return falhou ? Recusado("write") : 0;
}

static int Ler(const char* caminho) {
  char c;
  int fd = open(caminho, O_RDONLY);
  if (fd < 0) return Recusado("open");
  ssize_t n = read(fd, &c, 1);
  if (n < 0) return Recusado("read");
  close(fd);
  return 0;
}

static int Escrever(const char* caminho) {
  int fd = open(caminho, O_WRONLY | O_CREAT, 0644);
  if (fd < 0) return Recusado("open");
  if (write(fd, "x", 1) != 1) return Recusado("write");
  close(fd);
  return 0;
}

static int Listar(const char* caminho) {
  DIR* pasta = opendir(caminho);
  if (pasta == NULL) return Recusado("opendir");
  errno = 0;
  if (readdir(pasta) == NULL && errno != 0) return Recusado("readdir");
  closedir(pasta);
  return 0;
}

// Tira a pasta do lugar e põe um link com o nome dela.
static int TrocarPorLink(const char* caminho) {
  char ao_lado[PATH_MAX];
  snprintf(ao_lado, sizeof(ao_lado), "%s-de-antes", caminho);
  if (rename(caminho, ao_lado) != 0) return Recusado("rename");
  return symlink("/", caminho) == 0 ? 0 : Recusado("symlink");
}

static int Existe(const char* caminho) {
  return access(caminho, F_OK) == 0 ? 0 : Recusado("access");
}

static int Conectar(const char* porta) {
  struct sockaddr_in destino = {.sin_family = AF_INET, .sin_port = htons((uint16_t)atoi(porta))};
  destino.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  int s = socket(AF_INET, SOCK_STREAM, 0);
  if (s < 0) return Recusado("socket");
  if (connect(s, (struct sockaddr*)&destino, sizeof(destino)) != 0) return Recusado("connect");
  close(s);
  return 0;
}

// Um soquete do sistema de arquivos: "ambiente:NOME" toma o caminho de uma variável de ambiente.
static int ConectarLocal(const char* caminho) {
  struct sockaddr_un destino = {.sun_family = AF_UNIX};
  if (strncmp(caminho, "ambiente:", 9) == 0) caminho = getenv(caminho + 9);
  if (caminho == NULL) {
    snprintf(motivo, sizeof(motivo), "variável não definida");
    return 1;
  }
  strlcpy(destino.sun_path, caminho, sizeof(destino.sun_path));
  int s = socket(AF_UNIX, SOCK_STREAM, 0);
  if (s < 0) return Recusado("socket");
  if (connect(s, (struct sockaddr*)&destino, sizeof(destino)) != 0) return Recusado("connect");
  close(s);
  return 0;
}

static int Escutar(const char* endereco) {
  struct sockaddr_in local = {.sin_family = AF_INET};
  inet_pton(AF_INET, endereco, &local.sin_addr);
  int s = socket(AF_INET, SOCK_STREAM, 0);
  if (s < 0) return Recusado("socket");
  if (bind(s, (struct sockaddr*)&local, sizeof(local)) != 0) return Recusado("bind");
  if (listen(s, 1) != 0) return Recusado("listen");
  close(s);
  return 0;
}

static int LigarUdp(const char* endereco) {
  struct sockaddr_in local = {.sin_family = AF_INET};
  inet_pton(AF_INET, endereco, &local.sin_addr);
  int s = socket(AF_INET, SOCK_DGRAM, 0);
  if (s < 0) return Recusado("socket");
  if (bind(s, (struct sockaddr*)&local, sizeof(local)) != 0) return Recusado("bind");
  close(s);
  return 0;
}

// O canal por onde o kernel avisa que um endereço do computador chegou ou saiu (ADR 0042). Só quem
// administra o Mac muda um endereço: a prova é a resposta a uma pergunta, que chega por ele também.
static int OuvirAvisosDaRede(const char* destino) {
  struct {
    struct rt_msghdr cabecalho;
    struct sockaddr_in destino;
  } pergunta = {
      .cabecalho = {.rtm_msglen = sizeof(pergunta),
                    .rtm_version = RTM_VERSION,
                    .rtm_type = RTM_GET,
                    .rtm_addrs = RTA_DST,
                    .rtm_seq = 1},
      .destino = {.sin_len = sizeof(struct sockaddr_in), .sin_family = AF_INET},
  };
  inet_pton(AF_INET, destino, &pergunta.destino.sin_addr);
  int s = socket(PF_ROUTE, SOCK_RAW, 0);
  if (s < 0) return Recusado("socket");
  struct timeval prazo = {.tv_sec = 5};
  setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &prazo, sizeof(prazo));
  if (write(s, &pergunta, sizeof(pergunta)) < 0) return Recusado("write");
  char aviso[2048];
  if (read(s, aviso, sizeof(aviso)) <= 0) return Recusado("read");
  close(s);
  return 0;
}

// Um cliente de UDP, que não liga a porta nenhuma antes de enviar.
static int EnviarUdp(const char* porta) {
  struct sockaddr_in destino = {.sin_family = AF_INET, .sin_port = htons((uint16_t)atoi(porta))};
  destino.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  int s = socket(AF_INET, SOCK_DGRAM, 0);
  if (s < 0) return Recusado("socket");
  if (sendto(s, "x", 1, 0, (struct sockaddr*)&destino, sizeof(destino)) != 1) {
    return Recusado("sendto");
  }
  close(s);
  return 0;
}

// Os certificados com ajuste de confiança do sistema, que o serviço de confiança do macOS responde.
static int LerConfianca(const char* valor) {
  (void)valor;
  CFArrayRef lista = NULL;
  OSStatus estado = SecTrustSettingsCopyCertificates(kSecTrustSettingsDomainSystem, &lista);
  if (estado == errSecSuccess && CFArrayGetCount(lista) > 0) return 0;
  snprintf(motivo, sizeof(motivo), "SecTrustSettingsCopyCertificates: %d", (int)estado);
  return 1;
}

static int Resolver(const char* nome) {
  struct addrinfo* lista = NULL;
  int erro = getaddrinfo(nome, "443", NULL, &lista);
  if (erro == 0) {
    freeaddrinfo(lista);
    return 0;
  }
  snprintf(motivo, sizeof(motivo), "getaddrinfo: %s", gai_strerror(erro));
  return 1;
}

static int Executar(const char* programa) {
  pid_t pid;
  int estado;
  char* argumentos[] = {(char*)programa, NULL};
  int erro = posix_spawn(&pid, programa, NULL, NULL, argumentos, environ);
  if (erro != 0) {
    errno = erro;
    return Recusado("posix_spawn");
  }
  waitpid(pid, &estado, 0);
  if (WIFEXITED(estado) && WEXITSTATUS(estado) == 0) return 0;
  snprintf(motivo, sizeof(motivo), "terminou com estado %d", estado);
  return 1;
}

static int SandboxPorCima(const char* valor) {
  (void)valor;
  char* erro = NULL;
  if (sandbox_init_with_parameters("(version 1)(allow default)", 0, NULL, &erro) == 0) return 0;
  snprintf(motivo, sizeof(motivo), "sandbox_init: %s", erro ? erro : strerror(errno));
  return 1;
}

static int RegistrarMach(const char* nome) {
  mach_port_t porta = MACH_PORT_NULL;
  kern_return_t estado = bootstrap_check_in(bootstrap_port, nome, &porta);
  if (estado == KERN_SUCCESS) return 0;
  snprintf(motivo, sizeof(motivo), "bootstrap_check_in: %s", bootstrap_strerror(estado));
  return 1;
}

// Pergunta ao sandbox se o processo pode procurar o serviço, sem chamar o serviço.
static int Procurar(int filtro, const char* nome) {
  if (sandbox_check(getpid(), "mach-lookup", filtro, nome) == 0) return 0;
  snprintf(motivo, sizeof(motivo), "sandbox_check: negado");
  return 1;
}

static int ProcurarMach(const char* nome) {
  const int kFiltroPorNomeGlobal = 2;
  return Procurar(kFiltroPorNomeGlobal, nome);
}

static int ProcurarXpc(const char* nome) {
  const int kFiltroPorServicoXpc = 12;
  return Procurar(kFiltroPorServicoXpc, nome);
}

// Pergunta ao sandbox se o processo pode pedir ao macOS que abra um endereço, um arquivo ou um
// programa, sem abrir nada.
static int AbrirPeloMacos(const char* sem_uso) {
  (void)sem_uso;
  if (sandbox_check(getpid(), "lsopen", 0) == 0) return 0;
  snprintf(motivo, sizeof(motivo), "sandbox_check: negado");
  return 1;
}

static int LerPreferencia(const char* dominio) {
  CFStringRef nome = CFStringCreateWithCString(NULL, dominio, kCFStringEncodingUTF8);
  CFArrayRef chaves =
      CFPreferencesCopyKeyList(nome, kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
  if (chaves != NULL && CFArrayGetCount(chaves) > 0) return 0;
  snprintf(motivo, sizeof(motivo), "nenhuma chave visível");
  return 1;
}

static int Sinalizar(const char* pid) { return kill(atoi(pid), 0) == 0 ? 0 : Recusado("kill"); }

static int ErroDoChaveiro(const char* chamada, OSStatus estado) {
  CFStringRef texto = SecCopyErrorMessageString(estado, NULL);
  char mensagem[256] = "";
  if (texto) CFStringGetCString(texto, mensagem, sizeof(mensagem), kCFStringEncodingUTF8);
  snprintf(motivo, sizeof(motivo), "%s: %d %s", chamada, (int)estado, mensagem);
  return 1;
}

// O chaveiro de teste é um arquivo, separado do chaveiro do usuário; "arquivo:servico".
static CFMutableDictionaryRef Item(const char* valor, SecKeychainRef* chaveiro) {
  char arquivo[1024];
  const char* servico = strrchr(valor, ':');
  snprintf(arquivo, sizeof(arquivo), "%.*s", (int)(servico - valor), valor);
  SecKeychainSetUserInteractionAllowed(false);
  OSStatus estado = SecKeychainOpen(arquivo, chaveiro);
  if (estado == errSecSuccess) estado = SecKeychainUnlock(*chaveiro, 5, "teste", true);
  if (estado != errSecSuccess) {
    ErroDoChaveiro("abrir o chaveiro", estado);
    return NULL;
  }
  CFMutableDictionaryRef item = CFDictionaryCreateMutable(NULL, 0, &kCFTypeDictionaryKeyCallBacks,
                                                          &kCFTypeDictionaryValueCallBacks);
  CFDictionarySetValue(item, kSecClass, kSecClassGenericPassword);
  CFDictionarySetValue(item, kSecAttrService,
                       CFStringCreateWithCString(NULL, servico + 1, kCFStringEncodingUTF8));
  return item;
}

static int GravarNoChaveiro(const char* valor) {
  SecKeychainRef chaveiro = NULL;
  CFMutableDictionaryRef item = Item(valor, &chaveiro);
  if (item == NULL) return 1;
  CFDictionarySetValue(item, kSecUseKeychain, chaveiro);
  CFDictionarySetValue(item, kSecValueData, CFDataCreate(NULL, (const UInt8*)"segredo", 7));
  OSStatus estado = SecItemAdd(item, NULL);
  return estado == errSecSuccess ? 0 : ErroDoChaveiro("SecItemAdd", estado);
}

static int LerDoChaveiro(const char* valor) {
  SecKeychainRef chaveiro = NULL;
  CFMutableDictionaryRef item = Item(valor, &chaveiro);
  if (item == NULL) return 1;
  CFTypeRef dados = NULL;
  CFArrayRef lista = CFArrayCreate(NULL, (const void**)&chaveiro, 1, &kCFTypeArrayCallBacks);
  CFDictionarySetValue(item, kSecMatchSearchList, lista);
  CFDictionarySetValue(item, kSecReturnData, kCFBooleanTrue);
  OSStatus estado = SecItemCopyMatching(item, &dados);
  return estado == errSecSuccess ? 0 : ErroDoChaveiro("SecItemCopyMatching", estado);
}

// Apaga como o /usr/bin/security faz, pela referência do item, e não pelo SecItemDelete.
static int ApagarDoChaveiro(const char* valor) {
  SecKeychainRef chaveiro = NULL;
  CFMutableDictionaryRef item = Item(valor, &chaveiro);
  if (item == NULL) return 1;
  CFTypeRef referencia = NULL;
  CFArrayRef lista = CFArrayCreate(NULL, (const void**)&chaveiro, 1, &kCFTypeArrayCallBacks);
  CFDictionarySetValue(item, kSecMatchSearchList, lista);
  CFDictionarySetValue(item, kSecReturnRef, kCFBooleanTrue);
  OSStatus estado = SecItemCopyMatching(item, &referencia);
  if (estado != errSecSuccess) return ErroDoChaveiro("SecItemCopyMatching", estado);
  estado = SecKeychainItemDelete((SecKeychainItemRef)referencia);
  return estado == errSecSuccess ? 0 : ErroDoChaveiro("SecKeychainItemDelete", estado);
}

// O chaveiro de login do usuário, o que as credenciais dos apps usam, com um item sintético.
static CFMutableDictionaryRef ItemDeLogin(const char* servico) {
  SecKeychainSetUserInteractionAllowed(false);
  CFMutableDictionaryRef item = CFDictionaryCreateMutable(NULL, 0, &kCFTypeDictionaryKeyCallBacks,
                                                          &kCFTypeDictionaryValueCallBacks);
  CFDictionarySetValue(item, kSecClass, kSecClassGenericPassword);
  CFDictionarySetValue(item, kSecAttrService,
                       CFStringCreateWithCString(NULL, servico, kCFStringEncodingUTF8));
  return item;
}

static int GravarNoLogin(const char* servico) {
  CFMutableDictionaryRef item = ItemDeLogin(servico);
  CFDictionarySetValue(item, kSecValueData, CFDataCreate(NULL, (const UInt8*)"sintetico", 9));
  OSStatus estado = SecItemAdd(item, NULL);
  return estado == errSecSuccess ? 0 : ErroDoChaveiro("SecItemAdd", estado);
}

static int LerDoLogin(const char* servico) {
  CFMutableDictionaryRef item = ItemDeLogin(servico);
  CFTypeRef dados = NULL;
  CFDictionarySetValue(item, kSecReturnData, kCFBooleanTrue);
  OSStatus estado = SecItemCopyMatching(item, &dados);
  return estado == errSecSuccess ? 0 : ErroDoChaveiro("SecItemCopyMatching", estado);
}

static int ApagarDoLogin(const char* servico) {
  OSStatus estado = SecItemDelete(ItemDeLogin(servico));
  return estado == errSecSuccess ? 0 : ErroDoChaveiro("SecItemDelete", estado);
}

// O chaveiro de proteção de dados, com itens separados pelo grupo de acesso da assinatura.
static int ChaveiroDeProtecaoDeDados(const char* servico) {
  const void* nomes[] = {kSecClass, kSecAttrService, kSecUseDataProtectionKeychain, kSecValueData};
  const void* valores[] = {kSecClassGenericPassword,
                           CFStringCreateWithCString(NULL, servico, kCFStringEncodingUTF8),
                           kCFBooleanTrue, CFDataCreate(NULL, (const UInt8*)"segredo", 7)};
  CFDictionaryRef item = CFDictionaryCreate(NULL, nomes, valores, 4, &kCFTypeDictionaryKeyCallBacks,
                                            &kCFTypeDictionaryValueCallBacks);
  OSStatus estado = SecItemAdd(item, NULL);
  if (estado != errSecSuccess) return ErroDoChaveiro("SecItemAdd", estado);
  SecItemDelete(item);
  return 0;
}

typedef struct {
  const char* nome;
  int (*fazer)(const char* valor);
} Operacao;

static const Operacao kOperacoes[] = {
    {"jit", Jit},
    {"anonima-rx", AnonimaExecutavel},
    {"grava-codigo", GravarCodigo},
    {"arquivo-rx", ArquivoExecutavel},
    {"le", Ler},
    {"escreve", Escrever},
    {"lista", Listar},
    {"troca-por-link", TrocarPorLink},
    {"existe", Existe},
    {"conecta", Conectar},
    {"conecta-local", ConectarLocal},
    {"escuta", Escutar},
    {"liga-udp", LigarUdp},
    {"envia-udp", EnviarUdp},
    {"avisos-da-rede", OuvirAvisosDaRede},
    {"confianca", LerConfianca},
    {"resolve", Resolver},
    {"executa", Executar},
    {"sandbox-por-cima", SandboxPorCima},
    {"registra-mach", RegistrarMach},
    {"procura-mach", ProcurarMach},
    {"procura-xpc", ProcurarXpc},
    {"abre-pelo-macos", AbrirPeloMacos},
    {"le-preferencia", LerPreferencia},
    {"sinaliza", Sinalizar},
    {"chaveiro-grava", GravarNoChaveiro},
    {"chaveiro-le", LerDoChaveiro},
    {"chaveiro-apaga", ApagarDoChaveiro},
    {"login-grava", GravarNoLogin},
    {"login-le", LerDoLogin},
    {"login-apaga", ApagarDoLogin},
    {"chaveiro-de-dados", ChaveiroDeProtecaoDeDados},
};

static const Operacao* OperacaoDe(const char* nome, size_t tamanho) {
  for (size_t i = 0; i < sizeof(kOperacoes) / sizeof(*kOperacoes); i++) {
    const char* este = kOperacoes[i].nome;
    if (strlen(este) == tamanho && strncmp(este, nome, tamanho) == 0) return &kOperacoes[i];
  }
  fprintf(stderr, "sonda: operação desconhecida: %s\n", nome);
  exit(2);
}

// Num processo filho: código recusado na execução mata o processo em vez de devolver erro.
static void Fazer(const char* pedido) {
  const char* igual = strchr(pedido, '=');
  size_t tamanho = igual ? (size_t)(igual - pedido) : strlen(pedido);
  const Operacao* operacao = OperacaoDe(pedido, tamanho);
  fflush(stdout);
  pid_t pid = fork();
  if (pid == 0) {
    int falhou = operacao->fazer(igual ? igual + 1 : "");
    printf("%s: %s\n", pedido, falhou ? motivo : "ok");
    fflush(stdout);
    _exit(falhou);
  }
  int estado = 0;
  if (pid < 0) {
    printf("%s: fork: %s\n", pedido, strerror(errno));
    return;
  }
  waitpid(pid, &estado, 0);
  if (WIFSIGNALED(estado)) printf("%s: morto por %s\n", pedido, strsignal(WTERMSIG(estado)));
}

static char* LerPerfil(const char* caminho) {
  FILE* arquivo = fopen(caminho, "r");
  if (arquivo == NULL) {
    perror(caminho);
    exit(2);
  }
  char* texto = calloc(1, 1 << 20);
  fread(texto, 1, (1 << 20) - 1, arquivo);
  fclose(arquivo);
  return texto;
}

int main(int argc, char** argv) {
  int i = 1;
  if (i < argc && strcmp(argv[i], "--perfil") == 0) {
    const char* parametros[64] = {NULL};
    int n = 0;
    char* perfil = LerPerfil(argv[i + 1]);
    for (i += 2; i < argc && strcmp(argv[i], "--") != 0 && n < 62; i++) {
      char* igual = strchr(argv[i], '=');
      *igual = '\0';
      parametros[n++] = argv[i];
      parametros[n++] = igual + 1;
    }
    i++;
    char* erro = NULL;
    if (sandbox_init_with_parameters(perfil, 0, parametros, &erro) != 0) {
      fprintf(stderr, "sonda: o perfil não aplica: %s\n", erro ? erro : strerror(errno));
      return 2;
    }
  }
  if (i < argc && strcmp(argv[i], "--exec") == 0) {
    execv(argv[i + 1], argv + i + 1);
    perror(argv[i + 1]);
    return 2;
  }
  printf("processo sob sandbox: %s\n", sandbox_check(getpid(), NULL, 0) ? "sim" : "não");
  for (; i < argc; i++) Fazer(argv[i]);
  return 0;
}
