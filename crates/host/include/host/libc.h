// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A libc de fachada do processo do Runtime (ADR 0012), exportada pela libhost (crates/host): as
// funções da libc que recebem ou devolvem caminho e as de identidade, com o caminho do Android
// traduzido pela fachada e o uid do app, e as que falam com a rede (ADR 0042).
// Cada uma se comporta como a da libc de mesmo nome; o repasse de glue/libc as chama.

#ifndef HOST_LIBC_H_
#define HOST_LIBC_H_

#include <dirent.h>
#include <dlfcn.h>
#include <netdb.h>
#include <stdbool.h>
#include <stdio.h>
#include <sys/mount.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <sys/time.h>
#include <sys/types.h>

#ifdef __cplusplus
extern "C" {
#endif

int host_libc_open(const char* caminho, int flags, int modo);
int host_libc_creat(const char* caminho, mode_t modo);
FILE* host_libc_fopen(const char* caminho, const char* modo);
FILE* host_libc_freopen(const char* caminho, const char* modo, FILE* fluxo);
int host_libc_stat(const char* caminho, struct stat* estado);
int host_libc_lstat(const char* caminho, struct stat* estado);
int host_libc_fstat(int descritor, struct stat* estado);
int host_libc_access(const char* caminho, int modo);
int host_libc_mkdir(const char* caminho, mode_t modo);
int host_libc_rmdir(const char* caminho);
int host_libc_unlink(const char* caminho);
int host_libc_remove(const char* caminho);
int host_libc_chmod(const char* caminho, mode_t modo);
int host_libc_truncate(const char* caminho, off_t tamanho);
int host_libc_utimes(const char* caminho, const struct timeval* tempos);
int host_libc_mkfifo(const char* caminho, mode_t modo);
int host_libc_mknod(const char* caminho, mode_t modo, dev_t aparelho);
int host_libc_statfs(const char* caminho, struct statfs* estado);
int host_libc_statvfs(const char* caminho, struct statvfs* estado);
long host_libc_pathconf(const char* caminho, int nome);
DIR* host_libc_opendir(const char* caminho);
ssize_t host_libc_getxattr(const char* caminho, const char* nome, void* valor, size_t tamanho,
                           uint32_t posicao, int opcoes);
int host_libc_setxattr(const char* caminho, const char* nome, const void* valor, size_t tamanho,
                       uint32_t posicao, int opcoes);
ssize_t host_libc_listxattr(const char* caminho, char* nomes, size_t tamanho, int opcoes);
int host_libc_removexattr(const char* caminho, const char* nome, int opcoes);
int host_libc_chown(const char* caminho, uid_t uid, gid_t gid);
int host_libc_lchown(const char* caminho, uid_t uid, gid_t gid);
int host_libc_fchown(int descritor, uid_t uid, gid_t gid);
int host_libc_rename(const char* origem, const char* destino);
int host_libc_link(const char* origem, const char* destino);
int host_libc_symlink(const char* alvo, const char* link);
ssize_t host_libc_readlink(const char* caminho, char* saida, size_t tamanho);
char* host_libc_realpath(const char* caminho, char* saida);
char* host_libc_getcwd(char* saida, size_t tamanho);
int host_libc_chdir(const char* caminho);
int host_libc_mkstemp(char* modelo);
char* host_libc_mkdtemp(char* modelo);
FILE* host_libc_tmpfile(void);
int host_libc_execv(const char* caminho, char* const argv[]);
int host_libc_execve(const char* caminho, char* const argv[], char* const envp[]);
int host_libc_execvp(const char* arquivo, char* const argv[]);
void* host_libc_dlopen(const char* caminho, int modo);
char* host_libc_dlerror(void);
int host_libc_dladdr(const void* endereco, Dl_info* info);
// O caminho do hospedeiro de um caminho do Android em saida, para o repasse de std::filebuf::open;
// devolve 0 ou o errno do hospedeiro.
int host_libc_caminho(const char* caminho, bool escrita, char* saida, size_t tamanho);
// O ambiente sem as variáveis do hospedeiro (APKRUNTIME_FACHADA, DYLD_LIBRARY_PATH,
// __CF_USER_TEXT_ENCODING), que ficam no do processo para os processos filhos.
char* host_libc_getenv(const char* nome);
char*** host_libc_nsgetenviron(void);
void host_libc_registrar_environ(char*** variavel);
void host_libc_esquecer_environ(char*** variavel);
int host_libc_setenv(const char* nome, const char* valor, int substituir);
int host_libc_unsetenv(const char* nome);
int host_libc_putenv(char* texto);
uid_t host_libc_getuid(void);
gid_t host_libc_getgid(void);
int host_libc_socket(int familia, int tipo, int protocolo);
int host_libc_bind(int descritor, const struct sockaddr* endereco, socklen_t tamanho);
int host_libc_listen(int descritor, int fila);
int host_libc_getaddrinfo(const char* nome, const char* servico, const struct addrinfo* dicas,
                          struct addrinfo** resultado);
int host_libc_getnameinfo(const struct sockaddr* endereco, socklen_t tamanho, char* nome,
                          socklen_t tamanho_do_nome, char* servico, socklen_t tamanho_do_servico,
                          int flags);
int host_libc_connect(int descritor, const struct sockaddr* endereco, socklen_t tamanho);
ssize_t host_libc_sendto(int descritor, const void* dados, size_t quantos, int flags,
                         const struct sockaddr* endereco, socklen_t tamanho);
ssize_t host_libc_sendmsg(int descritor, const struct msghdr* mensagem, int flags);
// As que leem e escrevem num descritor: num socket que a rede levou embora, falham com
// ECONNABORTED.
ssize_t host_libc_read(int descritor, void* dados, size_t quantos);
ssize_t host_libc_readv(int descritor, const struct iovec* partes, int quantas);
ssize_t host_libc_recv(int descritor, void* dados, size_t quantos, int flags);
ssize_t host_libc_recvfrom(int descritor, void* dados, size_t quantos, int flags,
                           struct sockaddr* endereco, socklen_t* tamanho);
ssize_t host_libc_recvmsg(int descritor, struct msghdr* mensagem, int flags);
ssize_t host_libc_write(int descritor, const void* dados, size_t quantos);
ssize_t host_libc_writev(int descritor, const struct iovec* partes, int quantas);
ssize_t host_libc_send(int descritor, const void* dados, size_t quantos, int flags);

// O madvise com os conselhos do Android. MADV_DONTNEED deixa zerada a memória anônima, o que o do
// macOS não faz.
int host_libc_madvise(void* endereco, size_t tamanho, int conselho_do_android);

#ifdef __cplusplus
}
#endif

#endif  // HOST_LIBC_H_
