// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O hospedeiro da janela do processo do app (Degrau 1; ADR 0014), exportado pela libhost
// (crates/host): a tela que o app vê, a janela nativa com o título e o ícone do app, a superfície
// em que o libhwui desenha, a entrega de cada quadro à janela e a fila de eventos dela. Iniciado
// pelo executável do processo do app, na thread principal, antes da VM; sem ele (o dalvikvm),
// host_hospedeiro_tela devolve falso e a janela do app fica sem superfície. Os buffers são RGBA de
// 8 bits por canal, com alfa pré-multiplicado. Os erros são errno do Android.

#ifndef HOST_HOSPEDEIRO_H_
#define HOST_HOSPEDEIRO_H_

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum {
  // Buffers em memória comum, para os testes.
  HOST_MODO_SEM_JANELA = 0,
  // Janela nativa, que vem para a frente com o primeiro quadro.
  HOST_MODO_JANELA = 1,
  // Janela nativa atrás das outras, sem tomar o foco nem ícone no Dock.
  HOST_MODO_JANELA_DE_TESTE = 2,
};

// Na thread principal, antes de o processo criar outra: com janela, prepara o alocador dele para o
// motor das páginas (ADR 0022). 0, ou -1 com o motivo em erro.
int32_t host_hospedeiro_iniciar(int32_t modo, char* erro, size_t tamanho);
// O laço da thread principal; não volta.
__attribute__((noreturn)) void host_hospedeiro_executar(void);

// Termina o processo do app com o código, sem rodar destrutores nem o que depende da VM (ADR 0046):
// a janela some, a função de host_processo_ao_sair roda, e o processo sai no máximo 3,3 s depois de
// o fim começar. De qualquer thread, menos a principal.
__attribute__((noreturn)) void host_processo_sair(int32_t codigo);
// Registra, uma vez, o que termina antes de o processo sair: o desligamento do motor das páginas. A
// função recebe quantos milissegundos tem, e volta neles.
typedef void (*host_ao_sair)(int32_t prazo_ms);
void host_processo_ao_sair(host_ao_sair ao_sair);

typedef struct {
  uint32_t largura_px;
  uint32_t altura_px;
  uint32_t densidade_dpi;
  int64_t periodo_ns;
  // A aparência do sistema é a escura.
  bool escura;
} host_tela;

// A tela que o app vê agora; falso se o processo não tem hospedeiro de janela.
bool host_hospedeiro_tela(host_tela* saida);
// A cor, em ARGB, do que a janela mostra onde ainda não há quadro.
void host_hospedeiro_definir_fundo(uint32_t argb);
// A janela aparece com o primeiro quadro. O ícone é um PNG, ou nulo.
void host_hospedeiro_abrir_janela(const char* titulo, const uint8_t* icone, size_t tamanho);
// Título, ícone e visibilidade lidos da janela; devolve o tamanho do texto inteiro.
size_t host_hospedeiro_descrever_janela(char* destino, size_t tamanho);
uint64_t host_hospedeiro_quadros_entregues(void);
// 1 e o quadro (RGBA, linhas contíguas), 0 sem quadro, -1 se não cabe (com o tamanho).
int32_t host_hospedeiro_copiar_ultimo_quadro(uint8_t* destino, size_t tamanho, uint32_t* largura,
                                             uint32_t* altura);
// O que a janela mostra agora, com o fundo onde não há quadro, no mesmo formato: 1, ou -1 se não
// cabe.
int32_t host_hospedeiro_fotografar(uint8_t* destino, size_t tamanho, uint32_t* largura,
                                   uint32_t* altura);

// O que a janela recebeu do sistema, na ordem. As posições são em pixels, a partir do canto
// superior esquerdo da área de conteúdo, e os instantes no relógio monotônico.
enum {
  // O botão esquerdo do mouse como toque: acao é a AMOTION_EVENT_ACTION_* do dedo único.
  HOST_EVENTO_TOQUE = 0,
  // O foco do teclado: acao é 1 se a janela ganhou, 0 se perdeu.
  HOST_EVENTO_FOCO = 1,
  // A área de conteúdo mudou de tamanho ou de escala, ou a aparência do sistema mudou: tela é a que
  // o app passa a ver.
  HOST_EVENTO_TAMANHO = 2,
  // Tecla que não produz texto: acao é a AKEY_EVENT_ACTION_*, com codigo, modificadoras (AMETA_*) e
  // repeticao.
  HOST_EVENTO_TECLA = 3,
  // O texto que o teclado produziu, já composto, em UTF-16.
  HOST_EVENTO_TEXTO = 4,
  // O fim do app, pedido ao fechar a janela, ao sair do app ou no fim da sessão. A janela já sumiu.
  // O app que não chama host_processo_sair em 3 s é encerrado, com o motivo na saída de erro.
  HOST_EVENTO_FECHAR = 5,
  // A roda do mouse ou o trackpad na posição, com ou sem o foco: direita_px e baixo_px são quanto o
  // conteúdo anda, e a inércia do trackpad já vem do sistema.
  HOST_EVENTO_ROLAGEM = 6,
};
typedef struct {
  int32_t tipo;
  // O canal de entrada da janela do app a que o evento vai (host_canal_identificador), ou 0 se ele
  // não é de uma janela.
  uint64_t canal;
  int32_t acao;
  float x;
  float y;
  // O canto da janela do app, que ela tira da posição.
  float origem_x;
  float origem_y;
  int32_t direita_px;
  int32_t baixo_px;
  int64_t instante_ns;
  // Quando o gesto do toque começou, ou a tecla foi apertada.
  int64_t desceu_em_ns;
  host_tela tela;
  int32_t codigo;
  int32_t modificadoras;
  int32_t repeticao;
  // A janela perdeu o foco com a tecla apertada.
  bool cancelada;
  // Um atalho de edição com o Comando, que em modificadoras aparece com o Ctrl.
  bool do_comando;
  uint16_t* texto;
  size_t tamanho_do_texto;
} host_evento;

// O descritor pronto para leitura enquanto há evento na fila.
int32_t host_eventos_descritor(void);
// Tira o evento mais antigo; falso sem nenhum. Tirado um tamanho, host_hospedeiro_tela passa a dar
// a tela dele.
bool host_eventos_tirar(host_evento* saida);
// Libera o texto do evento, se ele tem.
void host_evento_liberar(host_evento* evento);

// Uma janela do app por cima da de baixo, que ocupa a área de conteúdo: a camada, o canto dela e o
// tamanho em pixels, e quanto o que está abaixo escurece, de 0 a 1.
typedef struct {
  uint64_t camada;
  int32_t x;
  int32_t y;
  uint32_t largura;
  uint32_t altura;
  float escurecer;
} host_camada_filha;

typedef struct {
  int32_t esquerda;
  int32_t topo;
  int32_t direita;
  int32_t fundo;
} host_retangulo;

// Uma janela do app, como a entrada a vê: o canal, a área, onde ela recebe toque, se toma também o
// toque fora dela, se é avisada do toque que vai para outra e se aceita o foco.
typedef struct {
  uint64_t canal;
  host_retangulo area;
  const host_retangulo* tocaveis;
  size_t quantos_tocaveis;
  bool modal;
  bool avisada_de_fora;
  bool focavel;
} host_janela_do_app;

// As janelas do app mudaram: a camada da de baixo (0 sem nenhuma), as das outras por cima dela e
// quem recebe a entrada, sempre da de baixo à de cima.
void host_janelas_arrumar(uint64_t base, const host_camada_filha* filhas, size_t quantas_filhas,
                          const host_janela_do_app* janelas, size_t quantas_janelas);

// Entrada feita pelo processo, para os testes, pelo caminho da entrada do sistema a partir da
// janela, com a posição em pontos do canto superior esquerdo da área de conteúdo.
enum { HOST_BOTAO_APERTA = 0, HOST_BOTAO_ARRASTA = 1, HOST_BOTAO_SOLTA = 2 };
void host_sintetizar_botao(int32_t acao, double x_pt, double y_pt);
// A roda do mouse, com o deslocamento do conteúdo em linhas, ou o trackpad, em pontos.
void host_sintetizar_rolagem(double x_pt, double y_pt, double direita, double baixo, bool trackpad);
void host_sintetizar_foco(bool foco);
void host_sintetizar_tamanho(double largura_pt, double altura_pt);
void host_sintetizar_escala(double escala);
// Antes de a janela abrir: o monitor em que ela vai abrir com outra escala.
void host_sintetizar_escala_do_monitor(double escala);
// O sistema passado à aparência escura ou à clara. Só nas janelas de teste.
void host_sintetizar_escura(bool escura);
// A janela toda coberta por outras ou minimizada, ou de volta à vista. A janela de teste ignora as
// que a cobrem de verdade.
void host_sintetizar_coberta(bool coberta);
enum {
  HOST_MODIFICADORA_SHIFT = 1,
  HOST_MODIFICADORA_CTRL = 2,
  HOST_MODIFICADORA_ALT = 4,
  HOST_MODIFICADORA_COMANDO = 8,
};
// O código virtual do macOS e o texto que a tecla dá com e sem as modificadoras; vazio, o texto é o
// do layout em uso.
void host_sintetizar_tecla(bool apertada, uint16_t codigo_do_macos, const char* texto,
                           const char* sem_modificadoras, uint32_t modificadoras);
// As modificadoras que ficam apertadas depois de uma delas mudar.
void host_sintetizar_modificadoras(uint32_t modificadoras);
void host_sintetizar_texto(const char* texto);
// Um texto que outro app copiou, na área de transferência dos testes.
void host_sintetizar_copiado(const char* texto);
// O botão de fechar da janela, ou sair do app.
void host_sintetizar_fechar(bool sair);
// O sistema manda sair: o fim da sessão, o desligamento do computador ou o Encerrar do Dock.
void host_sintetizar_fim_da_sessao(void);
// O pedido de abrir o app de novo, que o sistema manda ao processo enquanto ele vive.
void host_sintetizar_reabrir(void);
// A thread principal para de vez, e com ela o motor das páginas.
void host_sintetizar_principal_parada(void);

// A área de transferência do sistema, só com texto, em UTF-8. Nos testes, uma com nome próprio, ou
// só do processo sem janela. Um número que muda a cada conteúdo novo, posto por este processo ou
// por outro.
int64_t host_area_de_transferencia_geracao(void);
// Se há texto, sem lê-lo.
bool host_area_de_transferencia_tem_texto(void);
// O texto, sem NUL no fim, para host_texto_liberar, ou nulo. O sistema pode perguntar ao usuário se
// o app pode ler: só para quem cola.
uint8_t* host_area_de_transferencia_ler(size_t* tamanho);
void host_texto_liberar(uint8_t* texto, size_t tamanho);
// Troca o conteúdo, ou o apaga com texto nulo, e devolve a geração do novo.
int64_t host_area_de_transferencia_escrever(const uint8_t* texto, size_t tamanho);

// Por que um endereço não vai ao navegador do Mac.
enum {
  // Não é http nem https, leva credencial, ou é deste Mac ou da rede local.
  HOST_RECUSA_ENDERECO = 1,
  // A janela não tem o foco.
  HOST_RECUSA_FORA_DA_FRENTE = 2,
  // O usuário não clicou nem digitou nela há pouco, ou o que ele fez já abriu um endereço.
  HOST_RECUSA_SEM_ACAO_DO_USUARIO = 3,
  // O app não foi aberto pelo Lançador, que é quem cria o processo que abre.
  HOST_RECUSA_SEM_NAVEGADOR = 4,
};
// Manda o endereço, em UTF-8, ao navegador do Mac (ADR 0031): 0, ou o motivo de não mandar. Não
// espera o navegador. Num teste, ele só fica guardado.
int32_t host_abrir_endereco(const uint8_t* endereco, size_t tamanho);
// O último endereço mandado, para os testes; devolve o tamanho dele, ou 0.
size_t host_ultimo_endereco(char* destino, size_t tamanho);

typedef struct host_superficie host_superficie;

// Quantos buffers uma superfície tem no máximo.
enum { HOST_MAXIMO_DE_BUFFERS = 3 };

typedef struct {
  uint32_t indice;
  uint32_t largura;
  uint32_t altura;
  uint32_t linha_bytes;
  // Quantas entregas atrás o conteúdo foi para a janela (1 é a última); 0 se não vale nada.
  uint32_t idade;
  // Quanto a superfície esperou o sistema soltar um buffer.
  int64_t espera_ns;
  uint8_t* pixels;
} host_buffer;

// Uma superfície por camada (host_camada_identificador), com a densidade em que os buffers são
// desenhados; nulo com o errno em erro.
host_superficie* host_superficie_criar(uint64_t camada, uint32_t largura, uint32_t altura,
                                       uint32_t densidade_dpi, int32_t* erro);
void host_superficie_destruir(host_superficie* superficie);
// 0 e o buffer, ou o errno (ETIMEDOUT sem buffer livre no prazo).
int32_t host_superficie_tirar(host_superficie* superficie, int64_t prazo_ns, host_buffer* saida);
int32_t host_superficie_entregar(host_superficie* superficie, uint32_t indice);
int32_t host_superficie_devolver(host_superficie* superficie, uint32_t indice);

#ifdef __cplusplus
}
#endif

#endif  // HOST_HOSPEDEIRO_H_
