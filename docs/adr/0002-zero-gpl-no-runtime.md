---
status: accepted
---

# Nenhum código GPL no Runtime

> **Substituído em parte** pelo [ADR 0048](0048-projeto-aberto-sob-a-mpl.md), de 2026-12-24: o projeto é aberto e sem intenção de venda. A regra de zero GPL e a exceção do `ojluni` continuam valendo. No mesmo dia, a exceção passou a alcançar também o `art/openjdkjvm`, o arquivo do motor Java que vem do OpenJDK, sob a mesma licença ([G1](../guardrails.md#g1-licenças)).

O Runtime é distribuído como produto comercial de código fechado. Por isso só entra código sob Apache-2.0, BSD, MIT ou licença equivalente; ficam fora GPL, AGPL e código sem licença declarada. Decidido em 2026-12-17.

## Consequences

- ATL, WineDroid, Waydroid, Anzu e Mac.apk servem só como leitura, mesmo quando já resolvem um problema.
- A `bionic_translation` do ATL não tem licença declarada e também fica fora.
- O plano B de trocar o ART pelo HotSpot exige rever esta decisão antes de ser adotado. A exceção abaixo não cobre o HotSpot: a Classpath Exception do OpenJDK vale para a biblioteca de classes, e a VM é GPLv2 (leitura da licença, não parecer jurídico).

## Exceção: biblioteca de classes Java do Android

Decidida pelo dono do projeto em 2026-12-18, no portão P1. O `libcore/ojluni` do AOSP, que deriva do OpenJDK e está sob GPLv2 com Classpath Exception, entra no Runtime, inclusive com patches nossos. Sem ele não há framework Android real ([ADR 0001](0001-framework-android-real-no-processo.md)): não existe pacote que traga a biblioteca Java do Android sob outra licença, e todo aparelho Android a embarca.

- A exceção vale só para os arquivos do `libcore/ojluni`. Nenhum outro código GPL entra por ela.
- O produto oferece o fonte dessa biblioteca: a tag do AOSP usada e os nossos patches. O código próprio do Runtime continua fechado, que é o que a Classpath Exception permite. Isso é leitura da licença, não parecer jurídico; vale conferir com advogado antes da primeira distribuição externa.
- Patches no `ojluni` ficam em `patches/libcore/`, separados do resto, e são os únicos arquivos versionados que podem trazer o cabeçalho da GPLv2 com Classpath Exception.
