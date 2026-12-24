# Risco ARM64 -> x86_64 em hosts x86_64 (Windows/Linux)

Data: 2026-12-17. Escopo: APKs cujo código nativo existe só em `arm64-v8a`, rodando na micro-VM AOSP x86_64 (crosvm sobre WHPX/KVM). Não afeta o MVP: o Orca Mobile traz `x86_64`.

## 1. Conclusão

Não existe hoje um tradutor ARM64->x86_64 que seja ao mesmo tempo redistribuível comercialmente, maduro e válido para Intel **e** AMD. As três vias reais cobrem pedaços diferentes do problema:

| Via | Licença / acesso | Cobre | Bloqueio principal |
|---|---|---|---|
| Intel Bridge Technology (Houdini) | Contrato B2B pago com a Intel, cobrado por MAU para emuladores em PC | Hosts Intel | Contrato restringe a execução a "Intel-based device"; AMD fica fora. Preço só sob consulta |
| Digitalis (backend ARM64 aberto sobre Berberis) | Apache-2.0 | Intel e AMD | Projeto jovem (31 stars, 345 commits), sem auditoria de proveniência, 1,3x a 6,4x mais lento que nativo em CPU |
| `libndk_translation.so` do Google | Android SDK License (`android-sdk-arm-dbt-license`) | Intel e AMD | Sem canal de licenciamento; uso restrito a desenvolvimento de apps. NO-GO |

Recomendação: estratégia em camadas, com o tradutor tratado como componente plugável da imagem AOSP e não como dependência do core.

## 2. Fatos verificados

### 2.1 Berberis upstream (AOSP `main`)
Listagem direta de `platform/frameworks/libs/binary_translation` no `android.googlesource.com`: o único guest publicado é RISC-V. Existe apenas `enable_riscv64_to_x86_64.mk` e nenhum diretório ou arquivo com `arm64`/`aarch64` como guest. O framework (decoder, lite translator, heavy optimizer, interpreter, native bridge, proxies JNI/NDK) é Apache-2.0 e reutilizável; falta o front-end ARM64.

### 2.2 Tradutor do Google (`libndk_translation.so`)
- É distribuído dentro das imagens de emulador `google_apis`/`google_apis_playstore` x86_64 (API 34 a 37, segundo o README do Digitalis e hashes catalogados por terceiros). A imagem `default` não traz o tradutor.
- Sai sob uma licença própria do SDK, `android-sdk-arm-dbt-license`. O texto completo não foi obtido; o trecho colado em uma issue do Flutter (saída do `sdkmanager`) reproduz a Android SDK License com uma cláusula 4.7 dizendo que o software habilita a execução de propriedade intelectual da Arm Limited, e mantém a concessão 3.1 limitada a desenvolver apps para implementações Android compatíveis.
- Consequência: embutir, ou baixar na máquina do usuário para uso em runtime de consumo, cai fora da concessão. Projetos comunitários (redroid-ndk-translation, WSA-Next) publicam só hashes e scripts de extração exatamente por isso; esse padrão não serve a produto comercial.

### 2.3 Intel Bridge Technology (Houdini)
- A página de produto da Intel descreve o IBT como produto licenciado B2B com três modelos: royalty perpétuo por unidade (dispositivos), royalty por core/ano (servidores) e **cobrança por usuário ativo mensal para emuladores e lojas de apps em PC**. Preço só por contato (`IBT@intel.com`).
- O Software License Agreement público (versão de fevereiro de 2024) define "Company Platform" como emuladores Android de marca própria que incorporam o software **sem modificação**, "implemented on an Intel-based device(s)", e concede distribuição "solely for execution by an Intel-based device". Licença revogável, com prazo, sem sublicenciamento salvo distribuidores autorizados no Order Form.
- "End Users" é definido como consumidor em uso pessoal. Um runtime voltado a ferramenta de trabalho (caso Orca) pode exigir ajuste dessa definição no Order Form.
- Avaliação gratuita de 30 dias prevista no contrato.
- Não verificado: preço, versões de Android suportadas, e se o pacote atual cobre `arm64-v8a` além de ARM 32-bit.

### 2.4 Digitalis
- `DigitalisX64/digitalis`, Apache-2.0, descrito como backend ARM64 aberto para o Berberis público, sobre AOSP 16 (API 36, `android16-qpr2-release`). Três camadas: lite translator (JIT de passada única), heavy optimizer para regiões quentes e interpretador como fallback.
- Suíte própria: 159 módulos de exemplo ARM64-only (inclui React Native, Qt 6, Lynx) e varredura de 130+ APKs pré-compilados; a página não publica taxa de aprovação.
- Limitações declaradas: instruções não implementadas abortam com "Undefined arm64 instruction"; callbacks variádicos (`va_list`) citados como não cobríveis.
- Benchmarks do próprio projeto (execução `20261019`, 2 repetições, hardware não informado), melhor camada JIT contra o mesmo workload compilado para x86_64: bcrypt 1,3x a 1,4x mais lento, zstd 1,4x, argon2id 1,7x, yoga 3,7x, secp256k1 4,3x a 4,4x, pcre2 6,4x. Sem comparação com Houdini ou com o tradutor do Google.
- Riscos: maturidade (31 stars, 5 forks), ausência de declaração de proveniência do front-end ARM64 (o repositório traz configurações de agentes de IA; não há afirmação de clean-room), e nenhum mantenedor comercial. Forks derivados existem (Teto, Leptronator), o que indica uso, não garantia.

### 2.5 Precedente de mercado
A documentação do Google Play Games on PC (checklist de jogabilidade) declara que jogos com build só ARM ficam disponíveis em máquinas com CPU Intel **ou AMD**, e que o build x86-64 é "fortemente recomendado, mas não obrigatório". Ou seja: tradução ARM64 em AMD é viável tecnicamente, mas o único player que a distribui é o dono do tradutor fechado.

## 3. Tamanho real do problema

Não encontrei medição confiável da fração de apps ARM64-only (nenhum estudo de corpus de APKs). O que dá para afirmar:
- Só código nativo passa por tradução. Apps 100% Java/Kotlin rodam em qualquer host.
- Toolchains que geram `x86_64` por padrão: React Native/Expo, Flutter, .NET MAUI (9+). O risco se concentra em jogos Unity/Unreal configurados só para ARM64 e em apps que filtram ABIs para reduzir tamanho.
- APKs obtidos fora da Play (releases de desenvolvedor, espelhos) frequentemente oferecem variante universal ou `x86_64`.
- Em Apple Silicon o guest é ARM64 e o problema não existe.

## 4. Vias descartadas

- QEMU user-mode/TCG como tradutor: GPLv2, e não funciona como native bridge dentro de um processo ART x86_64.
- Emulação de sistema ARM64 completo no host x86_64: perda de desempenho de ordem de grandeza e mesma questão de licença do QEMU.
- Extração do tradutor do Google na máquina do usuário: fora da concessão da SDK License.

## 5. Estratégia recomendada

1. **MVP (Orca Mobile):** sem tradutor. Nada muda.
2. **Gate de ABI no instalador (v1):** inspecionar `lib/<abi>/` do APK. Sem libs nativas ou com `x86_64`: instala em qualquer host. Só `arm64-v8a`: instala em Apple Silicon e, em host x86_64, informa incompatibilidade em vez de falhar em runtime. Custo baixo, risco jurídico zero.
3. **Native bridge plugável na imagem AOSP (decisão de arquitetura, já na spec do MVP):** `ro.dalvik.vm.native.bridge` apontando para um módulo opcional, entregue como componente separado da imagem base. Permite trocar de tradutor sem refazer a imagem e distribuir um binário licenciado só para os hosts que o contrato cobre (verificação por CPUID).
4. **Fase 2, duas trilhas em paralelo:**
   - Comercial: consulta formal à Intel sobre IBT (preço por MAU, cobertura `arm64-v8a`, versão de Android, definição de End User, posição sobre AMD).
   - Técnica: due diligence do Digitalis como trilha para AMD e como alternativa sem royalty: auditoria de proveniência do front-end ARM64, cobertura de instruções (NEON/crypto), taxa de sucesso em apps reais e custo de manutenção de um fork.
5. **Critério de decisão da Fase 2:** se a Intel cobrir `arm64-v8a` com preço viável, IBT em hosts Intel e Digitalis (ou gate de ABI) em AMD; caso contrário, Digitalis endurecido para ambos, ou manter só o gate.

## 6. Pontos em aberto

- Windows on ARM: a busca indica que o crosvm só tem WHPX para x86_64 (aarch64 limitado a KVM/Gunyah/Geniezone). Não confirmei no código-fonte. Se verdadeiro, Windows ARM64 precisaria de outro VMM; fora do MVP.
- Texto integral da `android-sdk-arm-dbt-license`.
- Autoria do front-end ARM64 fechado do Google: uma issue de terceiros o atribuía à Arm, mas a página saiu do ar e não pude verificar.

## Fontes

- https://android.googlesource.com/platform/frameworks/libs/binary_translation/+/refs/heads/main/
- https://www.intel.com/content/www/us/en/developer/topic-technology/bridge-technology.html
- https://cdrdv2-public.intel.com/817127/IBT_SoftwareLicenseAgreement%20ver%201.0.pdf
- https://github.com/DigitalisX64/digitalis
- https://github.com/DigitalisX64/digitalis/blob/android-latest-release/CLAUDE.md
- https://github.com/DigitalisX64/digitalis/blob/android16/docs/benchmark-results.md
- https://github.com/fogelmanjg/redroid-ndk-translation
- https://github.com/flutter/flutter/issues/171673
- https://developer.android.com/games/playgames/checklist
- https://developer.android.com/games/playgames/pc-compatibility
