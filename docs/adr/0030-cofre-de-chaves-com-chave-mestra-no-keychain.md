---
status: accepted
---

# Cofre de chaves do Android com a operação no processo e a chave mestra no Keychain

O `AndroidKeyStore` do app é o provedor do próprio framework, sem mudança, e o Runtime atende o serviço que há por baixo dele, o `keystore2`. O Keychain guarda uma chave mestra por Instalação. Cada chave do app é derivada dela e do sal da chave, no processo, na hora do uso. Aceito pelo dono do projeto em 2026-12-23.

## O que foi verificado

- **[F]** O Orca Mobile usa o cofre por um módulo só, o `expo-secure-store`: chave AES de 256 bits, modo GCM, sem preenchimento, com o IV gerado pelo cofre e etiqueta de 128 bits. A lista saiu do código público do módulo (58.0.4) e do DEX do APK `android-v0.0.78`. O `androidx.biometric` também o usa, só no caminho da biometria.
- **[F]** O `AndroidKeyStoreProvider` do framework roda inteiro no Runtime sobre `IKeystoreService`, `IKeystoreSecurityLevel` e `IKeystoreOperation` no mesmo processo.
- **[F]** Sob o perfil de sandbox, usar o chaveiro de login pede acesso de escrita ao arquivo inteiro dele ([ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md)). O Keychain precisa ser lido antes.
- **[F]** Quando o serviço falha com um erro do `keystore2`, o framework o registra no log e responde ao app que a chave não existe. O `expo-secure-store` apaga o valor de uma chave que não existe.

## Como funciona

- **A chave mestra** são 32 bytes aleatórios num item do Keychain, com o identificador do Lançador como serviço. O Lançador a lê, ou a cria na primeira abertura, antes de trocar o ambiente, porque o macOS acha o chaveiro do usuário pelo `HOME`, e antes de aplicar o sandbox. O macOS só entrega o item a um programa com a identidade de quem o criou, e a do Lançador não muda na atualização do app ([ADR 0027](0027-lancador-fino-por-app-com-o-processo-no-runtime.md)). O que isso protege, e o que não, está abaixo.
- **Ninguém escolhe a chave antes do app.** Um item que já estava no Keychain quando o Lançador ainda não tinha criado o dele é trocado por um novo.
- **As chaves do app.** O segredo de cada uma é HKDF com SHA-256 da chave mestra, de um sal aleatório, do nome e das regras da chave: nome ou regra trocados no arquivo dão outra chave, que não abre o que a certa fechou. Em `cofre/chaves.json`, na Instalação, ficam o nome, as regras e o sal. Não há segredo em arquivo, nem cifrado.
- **As operações** são feitas pela BoringSSL do Runtime, com as regras da chave conferidas a cada uma: finalidade, modo, tamanho da etiqueta e de quem é o IV.
- **O que não é atendido** é recusado com o código do Android e o motivo, e nunca ignorado: RSA, curvas elípticas, HMAC, outros modos de AES, importação de chave, StrongBox, validade, limite de uso e autenticação do usuário. Entram quando um app pedir.
- **O nível de segurança** informado ao app é `SOFTWARE`, que é a verdade.
- **O cofre que não abre lança `IllegalStateException`**, e não um erro do `keystore2`: um Keychain trancado não pode parecer falta de chave e levar o app a apagar o valor.
- **Se a chave mestra sumiu, é outra ou não é entregue**, o cofre não abre, o arquivo das chaves fica como está, e nenhuma mestra nova é criada: a certa pode voltar, com o chaveiro destrancado ou restaurado. Quem abriu o app pelo Finder ou pelo Dock vê um aviso com o motivo. Para recomeçar sem os dados, o caminho é remover e instalar o app.
- **Nenhum diálogo.** A leitura do Keychain roda com a interação desligada. O que pediria a senha do usuário vira o motivo do erro, e o app abre do mesmo jeito.
- **O perfil de sandbox** do ADR 0029 passa a deixar escrever também em `cofre/`, com as mesmas regras de `dados/`: a pasta não sai do lugar nem vira link.
- **A remoção** do app apaga o item do Keychain e a Instalação.

## Só pelo Lançador

O executável do Runtime é o mesmo para todos os apps, e um item criado por ele não seria de nenhum. Por isso só o Lançador abre o cofre, e `apk-runtime executar` abre o app pelo Lançador quando a Instalação tem um.

O Lançador não aceita opção que mude código, pasta ou chaveiro, porque quem o roda com elas roda com a identidade dele. Os testes usam outro executável, compilado por eles, que o pacote não leva.

## O que protege e o que não

Protege as credenciais de um app contra:

- os outros apps do Runtime, que rodam sob o sandbox e têm outra identidade;
- quem só lê arquivos: uma cópia da pasta da Instalação, um backup, outro Mac.

**Não protege contra um programa que já roda como o usuário, fora do sandbox.** Os caminhos do Runtime e da Instalação ficam na `abertura.plist`, fora da assinatura do Lançador, e a validação de bibliotecas está desligada. Um programa assim pode apontar o Lançador para uma `libhost` trocada, ou para uma Instalação com outro APK e o mesmo pacote, e o código dele recebe a chave mestra com a identidade do Lançador. Pode também trocar os arquivos no lugar. Com assinatura ad hoc isso não se fecha: prender o Runtime na assinatura mudaria a identidade a cada versão dele, e o app perderia a chave.

Com Developer ID, a D6.10 fecha a parte do Runtime. Antes do `dlopen`, o Lançador confere que a `libhost` é assinada pelo mesmo desenvolvedor, e a validação de bibliotecas volta a ser ligada. A parte da Instalação continua aberta: o APK e o registro são arquivos do usuário.

Outros limites:

- Uma entrada apagada do `chaves.json` pode ser reposta por quem guardou uma cópia do arquivo, e a chave volta a valer. O Android impede isso com contador em hardware.
- A chave mestra e as derivadas são zeradas nos lugares em que o Runtime as guarda, quando deixam de ser usadas. A mestra fica na memória da VM enquanto o app roda, e as cópias que o Java, a BoringSSL e a Security fazem não são zeradas.

## Considered Options

- **Operação no processo, com chave derivada da mestra (escolhida).**
- **Operação no Keychain:** recusada. O chaveiro de arquivo não faz AES GCM com chave que não sai dele, e o de proteção de dados, com o Secure Enclave, pede um Team ID que a assinatura ad hoc não tem e só tem chaves de curva elíptica.
- **Um processo auxiliar fora do sandbox, dono das chaves:** recusada por ora. O app comprometido poderia usar as chaves, mas não as levar embora. Custa um segundo processo por app aberto e um protocolo entre os dois, para proteger do app chaves que só abrem dados dele mesmo. Fica como o caminho se um app guardar uma chave que autentica o usuário em outro lugar.
- **Cada chave do app num item do Keychain:** recusada. Chaves são criadas com o app aberto, já sob o sandbox.
- **O segredo de cada chave cifrado em arquivo com a mestra:** recusada enquanto só há chaves geradas aqui, porque derivar dispensa guardar. Será preciso para importar chave ou gerar par de RSA.

## Consequences

- O código do app roda no mesmo processo que a chave mestra e as derivadas: o cofre não esconde do app as chaves dele.
- Mudar o programa do Lançador, ou só recompilá-lo com outra versão das ferramentas, muda a identidade ad hoc dele, e o Keychain deixa de entregar a chave (ADR 0027). O app avisa, e não perde o arquivo, mas não a recupera sozinho. Com Developer ID a identidade passa a ser o identificador com o Team ID, e isso acaba. Até lá, uma distribuição precisa levar sempre o mesmo binário do Lançador, ou uma migração.
- Um app que nunca usou o cofre também tem um item no Keychain, criado na primeira abertura. Ler o item leva de 1 a 3 ms, e criá-lo, perto de 170 ms, uma vez.
- Levar a pasta da Instalação para outro Mac não leva as credenciais.
