# Degrau 6: Primeira entrega

**Estado:** Em andamento (iniciado em 2026-12-22) · **Prazo:** 4 semanas · **Critério de parada:** 8 semanas · **Ordem:** último Degrau

## Objetivo

O Orca Mobile, aberto por um Lançador assinado, pareia com o Orca desktop colando o código, abre uma sessão de terminal, aceita digitação e redimensionamento, roda sob sandbox e pode ser atualizado manualmente com um APK novo.

## Depende de

[Degrau 4](degrau-4-webview.md) e [Degrau 5](degrau-5-orca-tela-inicial.md) concluídos. Portão P3 (sandbox) e portão P5 (conta Apple Developer) decididos.

## App do Degrau

O Orca Mobile `android-v0.0.78`. No fim, uma passada com a versão mais recente publicada.

## Contexto

Do [levantamento do APK](../pesquisa/orca-mobile-superficie-android.md):

- O pareamento aceita o código colado, no formato `orca://pair?code=...`. O esquema `orca://` já pertence ao Orca desktop no mesmo Mac, e o Lançador não o registra.
- A conexão é por WebSocket direto ou por relay HTTPS, com criptografia própria do app.
- A página do terminal não está no APK: o desktop a envia, e o app a serve ao WebView por interceptação em um endereço `https` de domínio inválido.
- O motor do apksim é assinado com Developer ID e hardened runtime, com exceções de memória executável, e não usa App Sandbox.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| D6.1 | Rede de saída: sockets, resolução de nomes, TLS com o conjunto de autoridades certificadoras, WebSocket e HTTPS a partir do app | Teste contra um servidor local de teste: WebSocket com e sem TLS, e HTTPS |
| D6.2 | Serviço de conectividade informa rede disponível e muda de estado quando o Mac perde a rede | Marcadores de mudança de estado ao desligar e religar a rede do teste |
| D6.3 | Pareamento colando o código | No roteiro manual, com o Orca desktop real: o app mostra o desktop pareado |
| D6.4 | Sessão de terminal aberta: a página enviada pelo desktop carrega no WebView e mostra a sessão | No roteiro manual: o prompt do terminal aparece |
| D6.5 | Digitação chega ao terminal, incluindo teclas de controle, e a saída é desenhada | No roteiro manual: um comando digitado executa e a saída aparece |
| D6.6 | Redimensionar a janela redimensiona o terminal | No roteiro manual: o número de colunas informado pelo terminal muda com a janela |
| D6.7 | Atualização manual | Teste do Instalador: APK novo com mesmo pacote, mesma assinatura e versão igual ou maior troca o app e mantém os dados e o pareamento; os casos inválidos são recusados com mensagem; voltar atrás restaura o APK anterior |
| D6.8 | Sandbox ligado, na forma decidida no portão P3 | Teste: o processo do app não lê a pasta de usuário fora da Instalação, não lê outra Instalação, e só abre conexões de saída |
| D6.9 | Lançador gerado por Instalação: `.app` com o nome e o ícone do app, que inicia o Runtime | O Lançador aparece no Finder e no Dock com o ícone do Orca; abrir por ele equivale ao comando |
| D6.10 | Lançador e Runtime assinados com Developer ID, hardened runtime, e notarizados | O macOS abre o Lançador baixado sem aviso de desenvolvedor não identificado |
| D6.11 | Remoção completa | Depois de remover: sem Instalação, sem Lançador, sem entradas no Keychain, sem processo |
| D6.12 | Medições finais e passada com a versão mais recente do Orca Mobile | `docs/medicoes/primeira-entrega.md`; o roteiro manual repetido com o APK mais recente, com as diferenças anotadas |

**A D6.10 fica de fora.** O dono do projeto a adiou no portão P5, em 2026-12-24, e em 2026-12-29 decidiu não abrir a conta Apple Developer, pelo custo. O download público para Mac será [sem ela](degrau-i-instalador.md#objetivo). O que a meta descreve serve a quem quiser distribuir com a sua conta. **O risco que fica:** outro programa que rode na conta do usuário, fora do sandbox, pode trocar os arquivos do Runtime e chegar às senhas que o app guarda.

A D6.10 tem uma exigência a mais, que sai com ela, do [ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md): o Lançador confere que a `libhost` é assinada pelo mesmo desenvolvedor antes de a carregar, e o Lançador e o Runtime passam a rodar com a validação de bibliotecas ligada, sem o direito `disable-library-validation`. Teste: uma `libhost` com outra assinatura é recusada, e a chave do app não é lida.

Adiantadas em 2026-12-22, na frente Produto ([frentes em paralelo](README.md#frentes-em-paralelo)):

- **D6.7, pronta com o `hello-kotlin`** ([ADR 0028](../adr/0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md)): `apk-runtime atualizar PACOTE APK` e `voltar PACOTE`, com a assinatura conferida pelos esquemas 2, 3 e 3.1. A troca leva junto as bibliotecas nativas. O APK `android-v0.0.78` instala com a assinatura conferida. O pareamento se mantém ao atualizar para a 0.0.82 e ao voltar para a 0.0.78, conferido em 2026-12-24.
- **D6.9, pronta com o `hello-kotlin`** ([ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)): `instalar` cria o Lançador em `~/Applications`. Se um app do Mac já tem o nome do app, como o Orca desktop, o Lançador se chama "Orca (Android)", no arquivo e no que o macOS mostra. A comparação vale para `/Applications`, `~/Applications` e as pastas do sistema, com as subpastas, pelo nome do arquivo e pelo exibido, sem contar maiúsculas, acentos nem caracteres invisíveis, que saem do nome. `atualizar` renomeia o que já existe, sem mudar a identidade dele nem a pasta no disco: a chave no Keychain continua legível, e a referência do Dock segue a pasta. O Lançador que o usuário renomeou ou levou para outra pasta de apps fica onde está, com o nome que ele deu. Falta ver o do Orca no Finder e no Dock, na conferência.
- **D6.11, pronta**: `remover` apaga o Lançador, as credenciais do app no Keychain e a Instalação. Conferida também com o Orca Mobile pareado: nada dele fica nas pastas, no chaveiro, nos processos nem na Biblioteca do usuário (`aceite.py remover`).
- **D6.8, pronta com o `hello-kotlin` e o `hello-jni`** ([ADR 0029](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md)): o processo do app aplica o perfil próprio antes de carregar a VM. O teste confere cada regra com um caso permitido e um negado, e os negados também sem sandbox: arquivos de fora e de outra Instalação, `base.apk` e `instalacao.json`, soquete Unix de fora, o agente de chaves SSH, porta de escuta e serviço XPC fora do perfil. O Keychain de login só funcionaria sob o perfil com o arquivo dele inteiro exposto; por isso o app não o acessa, e o Lançador lê a chave mestra antes do perfil. Essa leitura entra com o cofre de chaves (D5.5), que é quem a usa. Com o WebView, é sob ele que o teste do pareamento roda.

Na frente Produto, em 2026-12-23:

- **O Runtime num lugar próprio** ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)): `apk-runtime runtime instalar`, `voltar` e `listar`. A troca vale de uma vez, com apps abertos, e o Lançador não muda de identidade. O app cujo Runtime some fecha, e o usuário sabe por quê. Teste: `scripts/teste_runtime.py`, só em pastas temporárias. O aviso na tela não foi visto: os testes o leem no log. Fica para a conferência.

Na frente Rede, em 2026-12-23:

- **D6.1, pronta com o `hello-rede`** ([ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md) e [ADR 0043](../adr/0043-autoridades-certificadoras-do-macos.md)): HTTPS e WebSocket, com e sem TLS, pelo `HttpsURLConnection` e pelo OkHttp do Orca Mobile, contra um servidor local com certificados feitos na hora, sob o sandbox. Cada erro (conexão recusada, tempo esgotado, nome inexistente, certificado de autoridade desconhecida, vencido, de outro nome e recusado no Mac) chega com a exceção do Android. A permissão INTERNET é conferida. O app só sai: não escuta nem neste computador. Teste: `scripts/teste_rede.py`.
- **D6.2, pronta com o `hello-rede`** ([ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)): o `connectivity` responde pelo monitor de rede do macOS e avisa cada mudança; nos testes, a rede cai, volta e muda de endereço por ordem deles. As conexões que a rede leva embora acabam com o erro do Android, e o app reconecta. Teste: `scripts/teste_rede.py`.
- **O aviso de rede local do macOS** ([ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)): quando aparece, e o que o Lançador passou a declarar.
- **O que não foi provado:** nenhum teste sai para a internet nem fala com outro aparelho. A primeira conexão de verdade é na [conferência manual da rede](degrau-6-conferencia-manual-da-rede.md).
- **Tradução de endereços e de opções de socket:** os shims não oferecem sockets, porque nenhuma biblioteca do Orca Mobile os pede. A tradução entre o Android e o macOS é a das constantes ([ADR 0008](../adr/0008-constantes-do-sistema-com-valores-do-android.md)), com o teste por tabela em `crates/host/src/constantes/testes.rs`.

Com o Orca Mobile 0.0.82, em 2026-12-24:

- **D6.12, a passada feita nos testes e as medições finais em [`primeira-entrega.md`](../medicoes/primeira-entrega.md), menos as que pedem alguém no Mac; falta o [roteiro de aceite](aceite-da-primeira-entrega.md).** A 0.0.82 roda sem mudança para ela, e a 0.0.78 continua sendo a referência. O que mudou no app e as duas respostas do Android que faltavam estão no [relatório](../../evidencias/degrau-6/relatorio-orca-mobile-0.0.82.md).
- **D6.7, com o pareamento mantido.** Pareado na 0.0.78 e atualizado para a 0.0.82, o app abre pareado e na mesma sessão de terminal. Teste: `tests/degrau-6-primeira-entrega/pareamento.py`.
- **A primeira abertura depois de `runtime instalar`** cai de 17,5 s para 1,1 s, porque o comando faz o macOS conferir o código antes ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md#nota-de-2026-12-24-depois-do-aceite)).
- **O terminal com um agente trabalhando** gasta 89 milhões de instruções por segundo no app e 43 milhões na página, com um quadro por atualização e só a linha que mudou redesenhada. Antes do nterp eram 134 e 48 ([medidas](../medicoes/degrau-6.md#o-mesmo-uso-medido-nos-testes)).
- **O app parado com agentes trabalhando** redesenhava a lista inteira 60 vezes por segundo por causa de indicadores de 20 pontos. Com dez agentes, a área caiu de 3,2 milhões para 69 mil pixels por quadro, e o gasto, de 1.329 para 832 milhões de instruções por segundo ([medidas](../medicoes/degrau-6.md#2026-12-24-a-lista-com-agentes-trabalhando)).

No pareamento, em 2026-12-23, com o Orca Mobile oficial contra um servidor de teste:

- **D6.3, D6.4, D6.5 e D6.6, aceitas pelo dono do projeto em 2026-12-24** com o Orca dele, no commit `f9dd045`, pelo endereço da rede local. Tudo o que o roteiro pedia funcionou: digitar, copiar, colar e mudar o tamanho da janela. **Seguem abertos para o aceite do Degrau**, porque o roteiro não os pedia: a queda do Wi-Fi, o sono do Mac, uma VPN e reabrir o app já pareado ([roteiro de aceite](aceite-da-primeira-entrega.md)).
- **O teste delas**, contra o servidor de teste: `tests/degrau-6-primeira-entrega/pareamento.sh`. O app pareia colando o código, abre a página que o servidor manda e um terminal; recebe acento, Ctrl+C, Tab, setas, Cmd+V e um programa de tela cheia; desenha uma saída contínua a 60 quadros por segundo; e muda as colunas com a janela (43, 82 e 107), igual em 1x e em 2x.
- **Cair e voltar.** O terminal responde de novo, na mesma sessão, depois de a rede cair com a conexão derrubada e de o servidor ou o app ficarem parados por 20 s. Fechado e aberto, o app continua pareado, com a credencial no cofre de chaves.
- **O servidor de teste é o do Orca instalado, isolado** (`orca/servidor.py` e `orca/isolamento.sb`): o orcad clonado para uma pasta temporária, em loopback, sob um perfil de sandbox que recusa a pasta do usuário, o chaveiro, o launchd, os outros processos e qualquer porta que não a dele. Cada sonda do isolamento também roda fora do sandbox, onde tem de funcionar. Sem o Orca instalado, o teste é pulado com aviso.
- **O que o app pareado pediu a mais:** `getAppActiveNotifications`, `getMyMemoryState` e `getMemoryInfo`, implementados. O `jobscheduler` continua ausente: só o Firebase o procura, e registra um aviso.
- **O defeito que o pareamento achou:** uma matriz grande nova vinha suja depois de uma coleta, em qualquer app ([a auditoria](../pesquisa/memoria-que-volta-zerada.md)).
- **Uma falha sem causa conhecida:** uma abertura de terminal voltou para a lista de projetos. Não se repetiu em 281, com carga e com pausas provocadas ([o que saiu da conta](../../evidencias/degrau-6/relatorio-do-pareamento.md#o-terminal-que-voltou-à-lista)). O teste guarda o diário da página quando acontece.
- **As medidas** estão em [`medicoes/degrau-6.md`](../medicoes/degrau-6.md). Com o terminal parado, o app gasta 34 milhões de instruções por segundo com o nterp, contra 52 antes. É do app, que pede um quadro a cada batida da tela ([a conta](../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada)).
- **O que não foi provado:** o relay da Orca, o sono do Mac de verdade e o `top`, que o isolamento do servidor barra.

D6.1 e D6.2 vêm antes de D6.3. D6.7 a D6.11 podem andar em paralelo com D6.3 a D6.6.

## Fora do escopo

- Áudio, notificações push, câmera, leitura de QR, abrir o app por link `orca://`.
- Atualização automática. A atualização é sempre um APK fornecido pelo usuário.
- Distribuição pública do Runtime ou do Lançador.
- Windows e Linux.

## Testes unitários

- Instalador, Atualização manual: pacote diferente, assinatura diferente, versão menor, APK corrompido, falha no meio da troca (a Instalação anterior continua íntegra), voltar atrás, atualização com o app aberto (recusada).
- Leitura da assinatura do APK: esquemas de assinatura presentes no APK do Orca Mobile, APK sem assinatura, assinatura que não confere com o conteúdo.
- Geração do Lançador: nome, identificador único por pacote, extração do ícone, pacote com caracteres inesperados.
- Rede: tradução de endereços e de opções de socket nos shims; erro de conexão recusada e de tempo esgotado chegam ao app com o código certo.
- Serviço de conectividade: contrato por método.
- Perfil de sandbox: cada regra tem um caso permitido e um negado.

## Validação

- **Automática, verificação local:** tudo que não precisa de um Orca desktop real: rede contra servidor local de teste, Instalador e Atualização manual, sandbox, geração do Lançador, remoção, e o app até a tela de pareamento. O terminal é exercitado com uma página de teste servida do mesmo jeito que a real.
- **Manual, com o Orca desktop real.** É a validação de aceite da Primeira entrega. O que dela ainda falta, com o que um programa já faz sozinho, está no [roteiro de aceite](aceite-da-primeira-entrega.md):
  1. Instalar o APK `android-v0.0.78` e abrir pelo Lançador. Esperado: sem aviso do macOS; tela inicial em até 3 s.
  2. No Orca desktop, gerar o código de pareamento, copiar e colar no app. Esperado: desktop pareado.
  3. Abrir uma sessão de terminal. Esperado: prompt visível.
  4. Digitar `echo ação` e Enter; depois Ctrl+C em um comando em execução. Esperado: saída correta; o comando é interrompido.
  5. Redimensionar a janela e rodar `tput cols`. Esperado: o número acompanha a largura.
  6. Usar por dez minutos com o Monitor de Atividade aberto. Esperado: memória e CPU dentro das metas, sem aquecimento nem ventoinha.
  7. Fechar e abrir. Esperado: continua pareado.
  8. Baixar a versão mais recente do APK e atualizar pelo comando. Esperado: versão nova, pareamento mantido.
  9. Tentar atualizar com um APK de outro app. Esperado: recusa com mensagem clara.
  10. Fechar. Esperado: nenhum processo do Runtime nem do CEF.
  11. Remover. Esperado: nada do app resta na máquina.

## Guardrails do Degrau

- Código de pareamento, chaves e conteúdo de terminal não entram em log, captura de tela de teste nem arquivo de referência. Os testes automáticos usam valores sintéticos e servidor local.
- A chave de assinatura fica no Keychain do macOS. Nunca no repositório.
- O Runtime não abre porta de escuta e não faz conexão que o app não pediu. O teste de D6.8 confere.
- A Atualização manual nunca apaga `dados/` e nunca deixa a Instalação em estado intermediário.
- Nenhum caminho de código específico para o pacote `dev.orca.app`.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [ ] D6.1 a D6.12 concluídas.
- [ ] Medições finais dentro do orçamento de [`plano.md`](../plano.md), ou desvio aprovado pelo dono do projeto e anotado.
- [ ] Roteiro de aceite executado pelo dono do projeto, os onze passos com o resultado esperado.
- [x] Todas as hipóteses de [`arquitetura.md`](../arquitetura.md) marcadas como provadas ou corrigidas.
- [ ] Portão P6: aceite da Primeira entrega registrado aqui.

### O que falta para fechar

Conferido em 2026-12-24, no `main` de `2e619ff`, e em 2026-12-28 no de `b3485a1`, já com o JIT no pacote. As metas D6.1 a D6.9 e D6.11 estão prontas, e a D6.10 fica de fora.

Em 2026-12-29, o dono do projeto disse que o que testou no app dele está certo, aceitou os desvios de 59,3 e 59,4 quadros por segundo e aceitou que valha [uma medida só da abertura a frio, 2,26 s](../medicoes/primeira-entrega.md#a-abertura-a-frio). **O aceite da Primeira entrega ficou em aberto**, enquanto ele usa o app.

| O que falta | De quem depende |
|---|---|
| D6.12: os dez minutos de uso medidos no Mac do dono. As outras medições finais estão em [`primeira-entrega.md`](../medicoes/primeira-entrega.md) | Medida, com alguém no Mac |
| O [roteiro de aceite](aceite-da-primeira-entrega.md), sem repetir o que um programa já confere: a queda do Wi-Fi, o sono do Mac, a VPN e o app aberto pelo Finder | Conferência do coordenador |
| O [Degrau 5](degrau-5-orca-tela-inicial.md#o-que-falta-para-fechar) concluído, de que este depende | Coordenador, com o que falta lá |
| O teste de integração em três verificações locais seguidas, e o registro de conclusão | Coordenador: a verificação só o roda com o Degrau marcado como concluído. Chamado à parte em 2026-12-24, ele passa, em 7 minutos e meio |
| Fechar o Degrau sem a D6.10, e o portão P6 | Decisão do dono do projeto |

## Riscos e saída

| Risco | Saída |
|---|---|
| Pareamento e terminal dependem de um Orca desktop | O teste automático usa um servidor do Orca isolado, quando o Orca está instalado; o Orca real fica no roteiro manual |
| A página real do terminal usa algo do WebView que o Degrau 4 não cobriu | Acrescentar à lista de APIs do Degrau 4, com teste no app de WebView, antes de corrigir aqui |
| A notarização recusa as exceções de memória executável | Há o precedente do apksim com Developer ID e hardened runtime; se recusar, levar ao dono do projeto com a mensagem exata da Apple |
| O sandbox quebra a rede local ou o Keychain | Ajustar o perfil regra a regra, com teste por regra |
| A versão mais recente do Orca Mobile exige algo novo | Anotar a diferença; se for pequena, entra aqui; se não, vira trabalho posterior e a entrega fica fixada em `android-v0.0.78` |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | |
| Commit | |
| Saída da verificação local | |
| Medições finais | [`docs/medicoes/primeira-entrega.md`](../medicoes/primeira-entrega.md) |
| Versão mais recente do Orca Mobile testada | 0.0.82, de 2026-12-22 ([relatório](../../evidencias/degrau-6/relatorio-orca-mobile-0.0.82.md)) |
| Aceite do dono do projeto | |
