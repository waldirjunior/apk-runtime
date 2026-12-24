// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Repasse da libc de fachada (ADR 0012): ligado em cada biblioteca e executável que o projeto
// compila, define com visibilidade oculta as funções da libc que recebem ou devolvem caminho, as de
// identidade e as que falam com a rede, e as repassa à libhost (crates/host, host/libc.h), que
// traduz o caminho do Android e chama a libc do sistema. As chamadas da própria imagem ligam a
// estas; as da libc do sistema e das outras imagens não mudam. Cada nome é o símbolo exato que a
// imagem importaria.

#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <host/libc.h>
#include <limits.h>
#include <stdarg.h>
#include <stddef.h>

#define REPASSE(simbolo) __asm__("_" simbolo) __attribute__((visibility("hidden"), used))

int repasse_open(const char* caminho, int flags, ...) REPASSE("open");
int repasse_open(const char* caminho, int flags, ...) {
  int modo = 0;
  if ((flags & O_CREAT) != 0) {
    va_list argumentos;
    va_start(argumentos, flags);
    modo = va_arg(argumentos, int);
    va_end(argumentos);
  }
  return host_libc_open(caminho, flags, modo);
}

int repasse_creat(const char* caminho, mode_t modo) REPASSE("creat");
int repasse_creat(const char* caminho, mode_t modo) { return host_libc_creat(caminho, modo); }

FILE* repasse_fopen(const char* caminho, const char* modo) REPASSE("fopen");
FILE* repasse_fopen(const char* caminho, const char* modo) {
  return host_libc_fopen(caminho, modo);
}

FILE* repasse_freopen(const char* caminho, const char* modo, FILE* fluxo) REPASSE("freopen");
FILE* repasse_freopen(const char* caminho, const char* modo, FILE* fluxo) {
  return host_libc_freopen(caminho, modo, fluxo);
}

int repasse_stat(const char* caminho, struct stat* estado) REPASSE("stat");
int repasse_stat(const char* caminho, struct stat* estado) {
  return host_libc_stat(caminho, estado);
}

int repasse_lstat(const char* caminho, struct stat* estado) REPASSE("lstat");
int repasse_lstat(const char* caminho, struct stat* estado) {
  return host_libc_lstat(caminho, estado);
}

int repasse_fstat(int descritor, struct stat* estado) REPASSE("fstat");
int repasse_fstat(int descritor, struct stat* estado) { return host_libc_fstat(descritor, estado); }

int repasse_access(const char* caminho, int modo) REPASSE("access");
int repasse_access(const char* caminho, int modo) { return host_libc_access(caminho, modo); }

int repasse_mkdir(const char* caminho, mode_t modo) REPASSE("mkdir");
int repasse_mkdir(const char* caminho, mode_t modo) { return host_libc_mkdir(caminho, modo); }

int repasse_rmdir(const char* caminho) REPASSE("rmdir");
int repasse_rmdir(const char* caminho) { return host_libc_rmdir(caminho); }

int repasse_unlink(const char* caminho) REPASSE("unlink");
int repasse_unlink(const char* caminho) { return host_libc_unlink(caminho); }

int repasse_remove(const char* caminho) REPASSE("remove");
int repasse_remove(const char* caminho) { return host_libc_remove(caminho); }

int repasse_chmod(const char* caminho, mode_t modo) REPASSE("chmod");
int repasse_chmod(const char* caminho, mode_t modo) { return host_libc_chmod(caminho, modo); }

int repasse_truncate(const char* caminho, off_t tamanho) REPASSE("truncate");
int repasse_truncate(const char* caminho, off_t tamanho) {
  return host_libc_truncate(caminho, tamanho);
}

int repasse_utimes(const char* caminho, const struct timeval tempos[2]) REPASSE("utimes");
int repasse_utimes(const char* caminho, const struct timeval tempos[2]) {
  return host_libc_utimes(caminho, tempos);
}

int repasse_mkfifo(const char* caminho, mode_t modo) REPASSE("mkfifo");
int repasse_mkfifo(const char* caminho, mode_t modo) { return host_libc_mkfifo(caminho, modo); }

int repasse_mknod(const char* caminho, mode_t modo, dev_t aparelho) REPASSE("mknod");
int repasse_mknod(const char* caminho, mode_t modo, dev_t aparelho) {
  return host_libc_mknod(caminho, modo, aparelho);
}

int repasse_statfs(const char* caminho, struct statfs* estado) REPASSE("statfs");
int repasse_statfs(const char* caminho, struct statfs* estado) {
  return host_libc_statfs(caminho, estado);
}

int repasse_statvfs(const char* caminho, struct statvfs* estado) REPASSE("statvfs");
int repasse_statvfs(const char* caminho, struct statvfs* estado) {
  return host_libc_statvfs(caminho, estado);
}

long repasse_pathconf(const char* caminho, int nome) REPASSE("pathconf");
long repasse_pathconf(const char* caminho, int nome) { return host_libc_pathconf(caminho, nome); }

DIR* repasse_opendir(const char* caminho) REPASSE("opendir");
DIR* repasse_opendir(const char* caminho) { return host_libc_opendir(caminho); }

ssize_t repasse_getxattr(const char* caminho, const char* nome, void* valor, size_t tamanho,
                         uint32_t posicao, int opcoes) REPASSE("getxattr");
ssize_t repasse_getxattr(const char* caminho, const char* nome, void* valor, size_t tamanho,
                         uint32_t posicao, int opcoes) {
  return host_libc_getxattr(caminho, nome, valor, tamanho, posicao, opcoes);
}

int repasse_setxattr(const char* caminho, const char* nome, const void* valor, size_t tamanho,
                     uint32_t posicao, int opcoes) REPASSE("setxattr");
int repasse_setxattr(const char* caminho, const char* nome, const void* valor, size_t tamanho,
                     uint32_t posicao, int opcoes) {
  return host_libc_setxattr(caminho, nome, valor, tamanho, posicao, opcoes);
}

ssize_t repasse_listxattr(const char* caminho, char* nomes, size_t tamanho, int opcoes)
    REPASSE("listxattr");
ssize_t repasse_listxattr(const char* caminho, char* nomes, size_t tamanho, int opcoes) {
  return host_libc_listxattr(caminho, nomes, tamanho, opcoes);
}

int repasse_removexattr(const char* caminho, const char* nome, int opcoes) REPASSE("removexattr");
int repasse_removexattr(const char* caminho, const char* nome, int opcoes) {
  return host_libc_removexattr(caminho, nome, opcoes);
}

int repasse_chown(const char* caminho, uid_t uid, gid_t gid) REPASSE("chown");
int repasse_chown(const char* caminho, uid_t uid, gid_t gid) {
  return host_libc_chown(caminho, uid, gid);
}

int repasse_lchown(const char* caminho, uid_t uid, gid_t gid) REPASSE("lchown");
int repasse_lchown(const char* caminho, uid_t uid, gid_t gid) {
  return host_libc_lchown(caminho, uid, gid);
}

int repasse_fchown(int descritor, uid_t uid, gid_t gid) REPASSE("fchown");
int repasse_fchown(int descritor, uid_t uid, gid_t gid) {
  return host_libc_fchown(descritor, uid, gid);
}

int repasse_rename(const char* origem, const char* destino) REPASSE("rename");
int repasse_rename(const char* origem, const char* destino) {
  return host_libc_rename(origem, destino);
}

int repasse_link(const char* origem, const char* destino) REPASSE("link");
int repasse_link(const char* origem, const char* destino) {
  return host_libc_link(origem, destino);
}

int repasse_symlink(const char* alvo, const char* link) REPASSE("symlink");
int repasse_symlink(const char* alvo, const char* link) { return host_libc_symlink(alvo, link); }

ssize_t repasse_readlink(const char* caminho, char* saida, size_t tamanho) REPASSE("readlink");
ssize_t repasse_readlink(const char* caminho, char* saida, size_t tamanho) {
  return host_libc_readlink(caminho, saida, tamanho);
}

// O cabeçalho da libc liga realpath a realpath$DARWIN_EXTSN; as imagens importam os dois nomes.
char* repasse_realpath(const char* caminho, char* saida) REPASSE("realpath");
char* repasse_realpath(const char* caminho, char* saida) {
  return host_libc_realpath(caminho, saida);
}

char* repasse_realpath_darwin(const char* caminho, char* saida) REPASSE("realpath$DARWIN_EXTSN");
char* repasse_realpath_darwin(const char* caminho, char* saida) {
  return host_libc_realpath(caminho, saida);
}

char* repasse_getcwd(char* saida, size_t tamanho) REPASSE("getcwd");
char* repasse_getcwd(char* saida, size_t tamanho) { return host_libc_getcwd(saida, tamanho); }

int repasse_chdir(const char* caminho) REPASSE("chdir");
int repasse_chdir(const char* caminho) { return host_libc_chdir(caminho); }

int repasse_mkstemp(char* modelo) REPASSE("mkstemp");
int repasse_mkstemp(char* modelo) { return host_libc_mkstemp(modelo); }

char* repasse_mkdtemp(char* modelo) REPASSE("mkdtemp");
char* repasse_mkdtemp(char* modelo) { return host_libc_mkdtemp(modelo); }

FILE* repasse_tmpfile(void) REPASSE("tmpfile");
FILE* repasse_tmpfile(void) { return host_libc_tmpfile(); }

int repasse_execv(const char* caminho, char* const argv[]) REPASSE("execv");
int repasse_execv(const char* caminho, char* const argv[]) {
  return host_libc_execv(caminho, argv);
}

int repasse_execve(const char* caminho, char* const argv[], char* const envp[]) REPASSE("execve");
int repasse_execve(const char* caminho, char* const argv[], char* const envp[]) {
  return host_libc_execve(caminho, argv, envp);
}

int repasse_execvp(const char* arquivo, char* const argv[]) REPASSE("execvp");
int repasse_execvp(const char* arquivo, char* const argv[]) {
  return host_libc_execvp(arquivo, argv);
}

void* repasse_dlopen(const char* caminho, int modo) REPASSE("dlopen");
void* repasse_dlopen(const char* caminho, int modo) { return host_libc_dlopen(caminho, modo); }

char* repasse_dlerror(void) REPASSE("dlerror");
char* repasse_dlerror(void) { return host_libc_dlerror(); }

int repasse_dladdr(const void* endereco, Dl_info* info) REPASSE("dladdr");
int repasse_dladdr(const void* endereco, Dl_info* info) { return host_libc_dladdr(endereco, info); }

// O ambiente que o código do build vê, sem as variáveis do hospedeiro: getenv, _NSGetEnviron (o
// System.getenv do libopenjdk) e a variável environ da imagem (o Os.environ do libjavacore), que a
// libhost mantém apontando para o ambiente filtrado.
char* repasse_getenv(const char* nome) REPASSE("getenv");
char* repasse_getenv(const char* nome) { return host_libc_getenv(nome); }

char*** repasse_nsgetenviron(void) REPASSE("_NSGetEnviron");
char*** repasse_nsgetenviron(void) { return host_libc_nsgetenviron(); }

char** repasse_environ REPASSE("environ");
char** repasse_environ = NULL;

__attribute__((constructor)) static void registrar_environ(void) {
  host_libc_registrar_environ(&repasse_environ);
}

// A biblioteca que um carregador de classes abriu sai da memória quando ele é coletado.
__attribute__((destructor)) static void esquecer_environ(void) {
  host_libc_esquecer_environ(&repasse_environ);
}

int repasse_setenv(const char* nome, const char* valor, int substituir) REPASSE("setenv");
int repasse_setenv(const char* nome, const char* valor, int substituir) {
  return host_libc_setenv(nome, valor, substituir);
}

int repasse_unsetenv(const char* nome) REPASSE("unsetenv");
int repasse_unsetenv(const char* nome) { return host_libc_unsetenv(nome); }

int repasse_putenv(char* texto) REPASSE("putenv");
int repasse_putenv(char* texto) { return host_libc_putenv(texto); }

uid_t repasse_getuid(void) REPASSE("getuid");
uid_t repasse_getuid(void) { return host_libc_getuid(); }

uid_t repasse_geteuid(void) REPASSE("geteuid");
uid_t repasse_geteuid(void) { return host_libc_getuid(); }

gid_t repasse_getgid(void) REPASSE("getgid");
gid_t repasse_getgid(void) { return host_libc_getgid(); }

gid_t repasse_getegid(void) REPASSE("getegid");
gid_t repasse_getegid(void) { return host_libc_getgid(); }

int repasse_socket(int familia, int tipo, int protocolo) REPASSE("socket");
int repasse_socket(int familia, int tipo, int protocolo) {
  return host_libc_socket(familia, tipo, protocolo);
}

int repasse_bind(int descritor, const struct sockaddr* endereco, socklen_t tamanho) REPASSE("bind");
int repasse_bind(int descritor, const struct sockaddr* endereco, socklen_t tamanho) {
  return host_libc_bind(descritor, endereco, tamanho);
}

int repasse_listen(int descritor, int fila) REPASSE("listen");
int repasse_listen(int descritor, int fila) { return host_libc_listen(descritor, fila); }

int repasse_getaddrinfo(const char* nome, const char* servico, const struct addrinfo* dicas,
                        struct addrinfo** resultado) REPASSE("getaddrinfo");
int repasse_getaddrinfo(const char* nome, const char* servico, const struct addrinfo* dicas,
                        struct addrinfo** resultado) {
  return host_libc_getaddrinfo(nome, servico, dicas, resultado);
}

int repasse_getnameinfo(const struct sockaddr* endereco, socklen_t tamanho, char* nome,
                        socklen_t tamanho_do_nome, char* servico, socklen_t tamanho_do_servico,
                        int flags) REPASSE("getnameinfo");
int repasse_getnameinfo(const struct sockaddr* endereco, socklen_t tamanho, char* nome,
                        socklen_t tamanho_do_nome, char* servico, socklen_t tamanho_do_servico,
                        int flags) {
  return host_libc_getnameinfo(endereco, tamanho, nome, tamanho_do_nome, servico,
                               tamanho_do_servico, flags);
}

int repasse_connect(int descritor, const struct sockaddr* endereco, socklen_t tamanho)
    REPASSE("connect");
int repasse_connect(int descritor, const struct sockaddr* endereco, socklen_t tamanho) {
  return host_libc_connect(descritor, endereco, tamanho);
}

ssize_t repasse_sendto(int descritor, const void* dados, size_t quantos, int flags,
                       const struct sockaddr* endereco, socklen_t tamanho) REPASSE("sendto");
ssize_t repasse_sendto(int descritor, const void* dados, size_t quantos, int flags,
                       const struct sockaddr* endereco, socklen_t tamanho) {
  return host_libc_sendto(descritor, dados, quantos, flags, endereco, tamanho);
}

ssize_t repasse_sendmsg(int descritor, const struct msghdr* mensagem, int flags) REPASSE("sendmsg");
ssize_t repasse_sendmsg(int descritor, const struct msghdr* mensagem, int flags) {
  return host_libc_sendmsg(descritor, mensagem, flags);
}

ssize_t repasse_read(int descritor, void* dados, size_t quantos) REPASSE("read");
ssize_t repasse_read(int descritor, void* dados, size_t quantos) {
  return host_libc_read(descritor, dados, quantos);
}

ssize_t repasse_readv(int descritor, const struct iovec* partes, int quantas) REPASSE("readv");
ssize_t repasse_readv(int descritor, const struct iovec* partes, int quantas) {
  return host_libc_readv(descritor, partes, quantas);
}

ssize_t repasse_recv(int descritor, void* dados, size_t quantos, int flags) REPASSE("recv");
ssize_t repasse_recv(int descritor, void* dados, size_t quantos, int flags) {
  return host_libc_recv(descritor, dados, quantos, flags);
}

ssize_t repasse_recvfrom(int descritor, void* dados, size_t quantos, int flags,
                         struct sockaddr* endereco, socklen_t* tamanho) REPASSE("recvfrom");
ssize_t repasse_recvfrom(int descritor, void* dados, size_t quantos, int flags,
                         struct sockaddr* endereco, socklen_t* tamanho) {
  return host_libc_recvfrom(descritor, dados, quantos, flags, endereco, tamanho);
}

ssize_t repasse_recvmsg(int descritor, struct msghdr* mensagem, int flags) REPASSE("recvmsg");
ssize_t repasse_recvmsg(int descritor, struct msghdr* mensagem, int flags) {
  return host_libc_recvmsg(descritor, mensagem, flags);
}

ssize_t repasse_write(int descritor, const void* dados, size_t quantos) REPASSE("write");
ssize_t repasse_write(int descritor, const void* dados, size_t quantos) {
  return host_libc_write(descritor, dados, quantos);
}

ssize_t repasse_writev(int descritor, const struct iovec* partes, int quantas) REPASSE("writev");
ssize_t repasse_writev(int descritor, const struct iovec* partes, int quantas) {
  return host_libc_writev(descritor, partes, quantas);
}

ssize_t repasse_send(int descritor, const void* dados, size_t quantos, int flags) REPASSE("send");
ssize_t repasse_send(int descritor, const void* dados, size_t quantos, int flags) {
  return host_libc_send(descritor, dados, quantos, flags);
}

// std::basic_filebuf<char>::open(const char*, ios_base::openmode) da libc++ do sistema abre pelo
// fopen de dentro dela, que a fachada não vê: o repasse traduz o caminho e chama o original.
#define ABRIR_DO_FILEBUF "_ZNSt3__113basic_filebufIcNS_11char_traitsIcEEE4openEPKcj"
// Os bits de std::ios_base::openmode da libc++ que escrevem: app, out e trunc.
#define ABERTURA_PARA_ESCRITA (0x01u | 0x10u | 0x20u)

typedef void* (*AbrirDoFilebuf)(void* filebuf, const char* caminho, unsigned modo);

void* repasse_abrir_do_filebuf(void* filebuf, const char* caminho, unsigned modo)
    REPASSE(ABRIR_DO_FILEBUF);
void* repasse_abrir_do_filebuf(void* filebuf, const char* caminho, unsigned modo) {
  char hospedeiro[PATH_MAX];
  int erro = host_libc_caminho(caminho, (modo & ABERTURA_PARA_ESCRITA) != 0, hospedeiro,
                               sizeof(hospedeiro));
  if (erro != 0) {
    errno = erro;
    return NULL;
  }
  AbrirDoFilebuf original = (AbrirDoFilebuf)dlsym(RTLD_NEXT, ABRIR_DO_FILEBUF);
  return original(filebuf, hospedeiro, modo);
}
