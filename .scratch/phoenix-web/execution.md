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

c5f8020f32 — PWA responsiva, reconexão, prova com chave não exportável, documentação e cenário automatizado de janela. Todas as sete etapas estão implementadas localmente, sem encerramento definitivo dos tickets.

## Revisão e aceite integrado

Base fixa d3049edf3e0f03c695c97cd0cbf2146b73522c3b. Revisões independentes e somente leitura. Correções locais em 922ad85bef e b022713713.

- Standards: instalação e início automático registrados no changelog. Centralizadas classificação das leituras e atualização assíncrona; estados da entrega, trechos de terminal, projeto e diretório da publicação receberam nomes explícitos. A segunda leitura apontou invalidação de paleta e comparação com rótulo; ambas corrigidas e revistas.
- Spec: corrigidos aviso de permissões, compartilhamento de grade, atenção independente do foco, remoção de worktree, recuperação da criação, invalidação no alcance da worktree e modificadores do teclado. Reanálise confirmou os sete pontos, inclusive recuperação do texto na recarga e preservação da navegação.
- 26784564d4: o Git para Windows enumerou uma junção externa no cenário de subpasta. A listagem e o diff agora protegem o caminho e a contagem lê pelo mesmo mecanismo do explorador. O cenário automatizado cria uma junção e confere que o arquivo externo não aparece.

### Evidências no Windows

- Compilação de depuração e de distribuição com Cargo, incluindo verificação Svelte/TypeScript e Vite. Cenário verifyPhoenixWeb com binário real em perfil descartável nas duas builds. Cópia release fora do checkout, sem Node no PATH do Phoenix, usada para ativar a interface e operar PowerShell. Não equivale a instalar o pacote em outra máquina.
- Chromium em desktop e emulação 390 × 844 e 844 × 390. Recusa, autorização, revogação ao vivo, desafio reutilizado rejeitado, oito caminhos inválidos ou ausentes recusados, origem indevida e cabeçalho Funnel rejeitados. Cache do service worker sem respostas de API. Início automático ligado e desligado, porta 3001 até 3003 e liberação na parada.
- Dois clientes no mesmo painel, presença e mesma saída; dois projetos com diretórios do PowerShell distintos. Shift+Tab e Ctrl+Tab conferidos por Console.ReadKey, Ctrl+C interrompeu o processo de teste. Resposta HTTP da criação descartada após sucesso; recarga antes da confirmação recuperou a aba única e o texto preparado sem execução automática.
- Agente ACP local: recusa de pergunta, reserva cancelada, segunda reserva mantida na recarga e entregue uma única vez; duas mensagens no transporte, depois interrupção e retorno a disponível. Arquivo de texto, binário, prévia, imagem, Git de subpasta com alteração preparada e outra local no mesmo arquivo e alerta ao mudar arquivo fora da subpasta.
- Amostras pontuais de memória privada do processo release antes e depois de ativar sem cliente oscilaram entre −0,6 e +1,2 MiB de diferença. Não estabelecem um limite nem comparam com build anterior. Sem medição de CPU ou banda em carga.

### Resultado da última revisão

- ef26f8e8a0 — os dois revisores apontaram que a primeira proteção de junções também escondia arquivos em edição. A listagem passou a excluir apenas caminhos com link ou junção; abertura do diff preserva a proteção do caminho com escrita concorrente. Standards e Spec confirmaram a correção, inclusive para submódulos. Sem achados pendentes dessas revisões.
- Após o ajuste: cargo build --locked em debug e release; 88 testes Rust passaram, 1 ignorado, 0 falhas nos filtros keys, chat_view, workspace, session, files, document e repository. Cenário de janela aprovado nas duas builds com arquivo aberto para escrita, junção, diff, chat, autorização, revogação e parada. O cenário de dois projetos também passou. Perfis e processos de teste removidos.
### Próxima etapa

Continuar a validação em uma tailnet de teste com Serve e HTTPS autorizados pelo administrador, Android e iOS físicos, e completar a matriz indicada nos tickets. Nenhum consentimento administrativo concedido, instalação em loja, publicação remota, push, PR ou deploy.
