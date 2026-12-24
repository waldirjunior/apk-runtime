---
status: accepted
---

# ART portado para o hospedeiro em vez de HotSpot com tradução de DEX

O código Java do app e do framework roda no ART do AOSP, portado para cada sistema hospedeiro, a começar pelo macOS arm64 a partir dos patches de `tiann/art-darwin`. Decidido em 2026-12-18 porque o ART dá o mesmo comportamento do Android e é Apache-2.0; no App âncora o trabalho pesado está em JavaScript e C++, então a velocidade do Java pesa pouco.

## Considered Options

- **HotSpot com tradução de DEX para bytecode JVM**, como em `aglose/apksim`: rejeitado como caminho principal. Tem JIT maduro e já roda apps, mas diverge do ART em comportamento e o OpenJDK é GPLv2 com Classpath Exception.

## Consequences

- O porte do ART é o trabalho mais incerto do projeto e fica sob o Critério de parada no Degrau 0.
- O HotSpot é o plano B se o Degrau 0 parar. Adotá-lo exige rever o ADR 0002.
- O porte de partida é só interpretador. Imagem de boot AOT e JIT entram conforme a medição de abertura a frio no Degrau 3.
