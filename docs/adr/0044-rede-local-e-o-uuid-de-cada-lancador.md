---
status: accepted
---

# Cada Lançador tem o próprio UUID e diz por que fala com a rede local

O macOS pergunta ao usuário, por app, se ele pode falar com outros aparelhos da rede local. Para a pergunta e a resposta serem de um app só, o Instalador põe no executável de cada Lançador um UUID feito do identificador dele, e no `Info.plist`, a frase que o macOS mostra (`NSLocalNetworkUsageDescription`). Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, na meta D6.1 do [Degrau 6](../roadmap/degrau-6-primeira-entrega.md).

## Quando o aviso aparece

Da nota técnica [TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy) da Apple, lida em 2026-12-23. Nada disto foi provocado neste Mac.

| O que o app faz | Pergunta? |
|---|---|
| Conecta por TCP, ou envia por UDP, a outro aparelho da mesma rede Wi-Fi ou cabeada | Sim, na primeira vez |
| Procura um nome `.local` | Sim, na primeira vez |
| Fala com a internet, pelo roteador, ou por uma VPN | Não |
| Fala com `localhost` | Não. A nota não cita o loopback; ele não é rede com difusão |
| Fala com este Mac pelo endereço dele na rede | Não deve. A nota não cita o caso. O macOS leva esse endereço por `lo0`, e a conexão de teste foi respondida na hora, sem registro de rede local no log |

A primeira tentativa costuma falhar enquanto o usuário não responde, e o app precisa tentar de novo. A Apple não documenta o erro que um socket recebe.

Quem responde é o app que o usuário abriu: pelo Lançador, o próprio Lançador, com o nome e a frase dele. Um programa aberto pelo Terminal é dispensado, e por isso `apk-runtime executar` não pergunta.

## Por que o UUID

O macOS identifica o programa pela assinatura e pelo UUID do executável, e a nota avisa que dois programas com o mesmo UUID confundem a permissão. O executável do Lançador é o mesmo para todos os apps ([ADR 0027](0027-lancador-fino-por-app-com-o-processo-no-runtime.md)), e o UUID vinha junto na cópia. O novo é sempre o mesmo para o mesmo app, e não muda quando o app ou o Runtime são atualizados.

## Consequences

- **A identidade de todos os Lançadores muda uma vez**, porque o executável e o `Info.plist` entram na assinatura. O Keychain reconhece o Lançador por ela: esta mudança precisa entrar antes de o cofre de chaves (D5.5) guardar a primeira chave mestra.
- **A assinatura do Lançador é ad hoc**, e a nota recomenda uma da Apple para a resposta do usuário ser lembrada. Falta conferir com a conta de desenvolvedor (portão P5).
- Na conferência manual, parear com o Orca desktop deste Mac não deve mostrar o aviso; com o de outro computador da rede, deve mostrar uma vez, com o nome do app.
