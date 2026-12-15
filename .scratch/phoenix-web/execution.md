# Execução — Phoenix Web

Fonte: [spec](spec.md). Checkout: C:/Users/Dev/orca/workspaces/Phoenix IDE/dev. Branch: dev. base_sha: d3049edf3e0f03c695c97cd0cbf2146b73522c3b. Índice e árvore inicialmente limpos. Sem tickets anteriores.

Fronteira confirmada: navegador com Phoenix real, efeitos no desktop e agentes de teste locais. API diretamente para falhas, permissões, reconexão e limites difíceis na UI. Aparelhos e tailnet reais exigem validação separada. Implementação local não encerra tickets antes da revisão e validação integrada.

## Etapa 01

[Ativar o servidor local e instalar a interface incorporada](issues/01-local.md) — depende de: Nenhum.

7f14f9dc0c — cargo build e smoke GPUI + Chromium com perfil isolado: a aba ausente na referência passou a abrir o endereço local; portas 3001, 3002 e 3003 liberadas a cada parada. Windows negou bind em 3000 (EACCES).

## Etapa 02

[Parear e acessar pela rede privada](issues/02-privado.md) — depende de: 01.

9cc7ab042b — cargo build, GPUI e Chromium: 401 sem credencial, 403 para outra origem, mesmo código nas duas telas, autorização e revogação após recarga. CLI encontrada na pasta de instalação, exigiu consentimento HTTPS; não concedido. Publicação efetiva e QR pendentes.

## Etapa 03

[Navegar por projetos e localizar sessões](issues/03-catalogo.md) — depende de: 02.

dccbfe226d — cargo build e teste com Chromium e GPUI: o projeto temporário e 0 sessões apareceram no cliente após reconectar sem novo pareamento; controle de revogação disponível no desktop.

## Etapa 04

[Conversar com agentes e criar abas](issues/04-chat.md) — depende de: 03.

5daa840626 — cargo build e Chromium conectado à IDE: nova aba Oh My Pi com agente ACP local, prompt inicial, rajada de 1.000 fragmentos, pergunta, recusa explícita, resposta final e contexto. Sem uso de modelo real.

## Etapa 05

[Operar o terminal interativo](issues/05-terminal.md) — depende de: 04.

e01867f2a6 — Build e Chromium: sessão PowerShell nova, entrada com acento e cálculo executado, saída ação-81 na grade remota.
## Etapa 06

[Consultar arquivos e Git](issues/06-arquivos.md) — depende de: 03.

be7fb21b9f — cargo build com svelte-check e Chromium: texto Rust, binário, prévia de arquivo acima de 1 MiB, imagem, lista Git e comparação unificada e lado a lado de arquivo novo.
## Etapa 07

[Usar a PWA em telas e redes diferentes](issues/07-continuidade.md) — depende de: 04, 05, 06.

Próxima etapa: 07.
