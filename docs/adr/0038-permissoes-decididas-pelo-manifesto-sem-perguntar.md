---
status: accepted
---

# As permissões são decididas pelo manifesto, e a perigosa fica negada sem perguntar

O Runtime decide cada permissão que o app pede como o Android na instalação, pelo nível de proteção de quem a define, e não mostra pergunta ao usuário. A permissão perigosa (câmera, microfone, notificações) fica negada. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, nas metas D5.4 e D5.7 do [Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md).

## Como funciona

- **Normal:** concedida. O nível vem do manifesto do próprio `framework-res`, lido só quando alguém pergunta.
- **Do próprio app:** concedida, porque a assinatura é a mesma.
- **Perigosa, de assinatura do sistema ou de quem não está instalado** (a do Play Services, por exemplo): negada.
- **O pedido em tempo de execução** segue o caminho do Android: o app abre o controlador de permissões, e a resposta volta pelo `onRequestPermissionsResult`, na hora, com a decisão acima. O app vê o mesmo que num aparelho em que o usuário negou de vez, e mostra a alternativa dele.

## Considered Options

- **Conceder tudo que o manifesto pede:** recusada. O app abriria a câmera e o microfone, que o Runtime não atende nesta entrega, e falharia mais adiante, sem mensagem.
- **Perguntar ao usuário já:** adiada. Hoje nenhuma permissão perigosa tem o que liberar.

## Consequences

- Quem trouxer a câmera, o áudio ou as notificações precisa trazer a pergunta junto, na camada de hospedeiro, e guardar a resposta na Instalação.
- A decisão está num lugar só, `PermissoesDoApp`, que os gerentes de atividades, de pacotes, de permissões e de conectividade consultam.
