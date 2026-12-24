// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Descritores, pastas e caminhos: as opções, as estruturas e os erros têm os números do Android, e
// os caminhos passam pela fachada.

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/random.h>
#include <poll.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/ioctl.h>
#include <sys/sendfile.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <unistd.h>

#include "casos.h"

int __open_2(const char*, int);
ssize_t __read_chk(int, void*, size_t, size_t);
ssize_t __write_chk(int, const void*, size_t, size_t);

CASO(descritores) {
  const char* caminho = PASTA "descritores";
  const int f = open(caminho, O_RDWR | O_CREAT | O_EXCL | O_CLOEXEC, 0640);
  CONFERIR(f >= 0 && fcntl(f, F_GETFD) == FD_CLOEXEC);
  CONFERIR(open(caminho, O_RDWR | O_CREAT | O_EXCL, 0640) == -1 && errno == EEXIST);
  CONFERIR(write(f, "0123456789", 10) == 10 && __write_chk(f, "ab", 2, 2) == 2);
  char t[8];
  CONFERIR(lseek(f, 2, SEEK_SET) == 2 && read(f, t, 3) == 3 && memcmp(t, "234", 3) == 0);
  CONFERIR(pread(f, t, 2, 10) == 2 && memcmp(t, "ab", 2) == 0 && lseek64(f, 0, SEEK_CUR) == 5);
  CONFERIR(__read_chk(f, t, 4, sizeof(t)) == 4 && memcmp(t, "5678", 4) == 0);
  CONFERIR(ftruncate(f, 4) == 0 && lseek(f, 0, SEEK_END) == 4 && fsync(f) == 0);
  CONFERIR(truncate(caminho, 3) == 0 && fchmod(f, 0600) == 0);
  struct stat s;
  CONFERIR(fstat(f, &s) == 0 && s.st_size == 3 && s.st_mode == (S_IFREG | 0600));
  const int copia = dup(f);
  CONFERIR(copia != f && flock(copia, LOCK_EX | LOCK_NB) == 0 && close(copia) == 0);
  CONFERIR(close(f) == 0 && close(f) == -1 && errno == EBADF);
  const int leitura = __open_2(caminho, O_RDONLY);
  CONFERIR(leitura >= 0 && write(leitura, "x", 1) == -1 && errno == EBADF);
  CONFERIR(isatty(leitura) == 0 && errno == ENOTTY);
  struct pollfd espera = {.fd = leitura, .events = POLLIN};
  CONFERIR(poll(&espera, 1, 1000) == 1 && espera.revents == POLLIN);
  close(leitura);
  CONFERIR(unlink(caminho) == 0 && access(caminho, F_OK) == -1 && errno == ENOENT);
  return NULL;
}

CASO(caminhos) {
  CONFERIR(mkdir(PASTA "p", 0700) == 0 && mkdir(PASTA "p", 0700) == -1 && errno == EEXIST);
  const int p = open(PASTA "p", O_RDONLY | O_DIRECTORY);
  const int f = openat(p, "a", O_WRONLY | O_CREAT, 0600);
  CONFERIR(p >= 0 && f >= 0 && close(f) == 0);
  CONFERIR(fchmodat(p, "a", 0644, 0) == 0);
  struct stat s;
  CONFERIR(stat(PASTA "p/a", &s) == 0 && (s.st_mode & 07777) == 0644 && s.st_uid == getuid());
  const struct timespec momentos[2] = {{1000000000, 0}, {1234567890, 500}};
  CONFERIR(utimensat(AT_FDCWD, PASTA "p/a", momentos, 0) == 0);
  CONFERIR(stat(PASTA "p/a", &s) == 0 && s.st_mtime == 1234567890 && s.st_atime == 1000000000);
  CONFERIR(link(PASTA "p/a", PASTA "p/b") == 0 && stat(PASTA "p/b", &s) == 0 && s.st_nlink == 2);
  CONFERIR(symlink("a", PASTA "p/s") == 0 && lstat(PASTA "p/s", &s) == 0 && S_ISLNK(s.st_mode));
  char t[64];
  CONFERIR(readlink(PASTA "p/s", t, sizeof(t)) == 1 && t[0] == 'a');
  CONFERIR(rename(PASTA "p/b", PASTA "p/c") == 0 && access(PASTA "p/b", F_OK) == -1);
  char* real = realpath(PASTA "p/../p/s", NULL);
  CONFERIR(real != NULL && strcmp(real, PASTA "p/a") == 0);
  free(real);
  CONFERIR(remove(PASTA "p") == -1 && errno == ENOTEMPTY);
  CONFERIR(unlinkat(p, "a", 0) == 0 && unlinkat(p, "s", 0) == 0 && remove(PASTA "p/c") == 0);
  CONFERIR(close(p) == 0 && unlinkat(AT_FDCWD, PASTA "p", AT_REMOVEDIR) == 0);
  return NULL;
}

CASO(pasta_de_trabalho) {
  char t[64];
  CONFERIR(mkdir(PASTA "w", 0700) == 0 && chdir(PASTA "w") == 0);
  CONFERIR(getcwd(t, sizeof(t)) == t && strcmp(t, PASTA "w") == 0);
  CONFERIR(getcwd(t, 3) == NULL && errno == ERANGE);
  const int f = open("relativo", O_WRONLY | O_CREAT, 0600);
  CONFERIR(f >= 0 && close(f) == 0 && unlink(PASTA "w/relativo") == 0);
  CONFERIR(chdir("/") == 0 && getcwd(t, sizeof(t)) == t && strcmp(t, "/") == 0);
  CONFERIR(remove(PASTA "w") == 0 && opendir("/") == NULL && errno == EACCES);
  return NULL;
}

static int contar(DIR* pasta) {
  int vistos = 0;
  for (struct dirent* e; (e = readdir(pasta)) != NULL;) {
    if (e->d_name[0] == '.') continue;
    vistos += e->d_type == DT_REG && strncmp(e->d_name, "arquivo", 7) == 0 ? 1 : 100;
  }
  return vistos;
}

CASO(listagem) {
  CONFERIR(mkdir(PASTA "l", 0700) == 0);
  close(open(PASTA "l/arquivo1", O_WRONLY | O_CREAT, 0600));
  close(open(PASTA "l/arquivo2", O_WRONLY | O_CREAT, 0600));
  DIR* pasta = opendir(PASTA "l");
  CONFERIR(pasta != NULL && contar(pasta) == 2 && closedir(pasta) == 0);
  pasta = fdopendir(open(PASTA "l", O_RDONLY | O_DIRECTORY));
  CONFERIR(pasta != NULL && contar(pasta) == 2 && closedir(pasta) == 0);
  CONFERIR(opendir(PASTA "l/arquivo1") == NULL && errno == ENOTDIR);
  CONFERIR(unlink(PASTA "l/arquivo1") == 0 && unlink(PASTA "l/arquivo2") == 0);
  CONFERIR(remove(PASTA "l") == 0);
  return NULL;
}

CASO(sistema_de_arquivos) {
  struct statvfs v;
  CONFERIR(statvfs(PASTA, &v) == 0 && v.f_bsize > 0 && v.f_blocks >= v.f_bfree);
  CONFERIR(v.f_namemax == 255 && pathconf(PASTA, _PC_NAME_MAX) == 255);
  const int de = open(PASTA "de", O_RDWR | O_CREAT | O_TRUNC, 0600);
  const int para = open(PASTA "para", O_RDWR | O_CREAT | O_TRUNC, 0600);
  CONFERIR(write(de, "transferido", 11) == 11);
  off_t posicao = 5;
  CONFERIR(sendfile(para, de, &posicao, 100) == 6 && posicao == 11);
  char t[8];
  CONFERIR(pread(para, t, sizeof(t), 0) == 6 && memcmp(t, "ferido", 6) == 0);
  close(de);
  close(para);
  CONFERIR(unlink(PASTA "de") == 0 && unlink(PASTA "para") == 0);
  return NULL;
}

// O pedido que a libc++ faz (std::random_device::entropy), o único que os shims atendem.
CASO(controle_de_dispositivo) {
  const int f = open("/dev/urandom", O_RDONLY);
  int bits = 0;
  CONFERIR(f >= 0 && ioctl(f, RNDGETENTCNT, &bits) == 0 && bits == 256 && close(f) == 0);
  return NULL;
}

const struct caso kArquivos[] = {
    {"arquivos: descritores", descritores},
    {"arquivos: caminhos", caminhos},
    {"arquivos: pasta de trabalho", pasta_de_trabalho},
    {"arquivos: listagem", listagem},
    {"arquivos: sistema de arquivos", sistema_de_arquivos},
    {"arquivos: controle de dispositivo", controle_de_dispositivo},
    {NULL, NULL},
};
