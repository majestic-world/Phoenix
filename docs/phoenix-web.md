# Phoenix Web: arquitetura e invariantes

O Phoenix Web é a interface de controle remoto da mesma instância do Phoenix para Windows, não um gerenciador de processos separado. Cada publicação pertence a uma instância e a um perfil; não agrega outras instâncias.

## Empacotamento e processo

- O servidor HTTP e WebSocket roda em Rust, com Axum e Tokio, apenas enquanto o acesso está ativo. Os arquivos de `web/dist/` são incorporados ao executável por `rust-embed`; a distribuição funciona sem Node.js, diretório web adjacente, servidor externo ou CDN.
- A interface usa Svelte 5, TypeScript e Vite. `web/build.mjs`, chamado pelo `build.rs`, instala as dependências pelo lockfile, gera a PWA e versiona os recursos estáticos. A compilação falha se a interface não puder ser gerada.
- O visual segue o tema **Grafite** do desktop, com as mesmas fontes, ícones do Lucide e ícones de arquivo, qualquer que seja o tema escolhido no computador. Ao mudar a paleta `GRAPHITE` em `src/theme.rs`, atualize as variáveis de `web/src/style.css`.
- Rede, serialização, disco, Git e supervisão da CLI do Tailscale ficam fora da thread da interface. Uma ponte tipada e limitada encaminha ações e leituras ao controlador da IDE; entidades GPUI ficam na thread apropriada.
- A ponte reutiliza as sessões, abas e o processamento de eventos do chat e do terminal. Não cria um segundo histórico completo nem outro consumidor das filas nativas. Dados remotos só são produzidos quando há assinantes.

## Ativação e publicação privada

- O acesso começa desligado. **Iniciar automaticamente com o Phoenix** é uma escolha separada, também desligada; desativar o servidor não desmarca essa opção. Com início automático ligado, uma parada manual vale só até a próxima abertura.
- O servidor escuta somente em `127.0.0.1`. Ele tenta a primeira porta disponível a partir da 3000, pulando portas usadas como destino do Tailscale Serve; conflito de porta não é falha geral de inicialização. A URL só é anunciada depois que o servidor está ativo. Parar ou desativar bloqueia novas ações, encerra conexões, retira a publicação própria e libera porta, tarefas e buffers.
- A publicação remota usa o Tailscale Serve privado como proxy HTTPS para a porta local efetiva, em processo supervisionado e vinculado à instância. O Phoenix recusa rotas Funnel, não altera outras regras da rede e não usa publicação persistente, reset global, login, instalação ou consentimento administrativo automático. HTTPS, MagicDNS e autorização continuam sob controle do usuário e da rede Tailscale.
- A preferência é a porta 443; em conflito com serviço existente, outra porta HTTPS compatível pode ser escolhida e reutilizada enquanto estiver livre. A publicação recusa se outro serviço já encaminhar a porta local; antes de anunciar a URL, confere a rota privada efetiva e confirma que ela não habilita Funnel. O endereço administrativo de autorização é distinguido da URL de acesso. Mudança inevitável de nome ou porta externa é comunicada porque pode exigir novo pareamento ou instalação.
- Falha da CLI, queda de rede ou falha de publicação preservam o servidor local e as sessões. A reconexão do Serve é explícita (**Tentar novamente**), sem sondagem contínua. Cancelar a saída da IDE mantém o serviço ativo; sair ou desativar encerra a publicação daquela instância.

## Confiança e autorização

- Páginas de terceiros no computador e clientes ainda não pareados são não confiáveis. O alcance da tailnet não substitui a autorização do Phoenix: o endereço local também exige autorização para dados e ações.
- Antes da autorização, só a interface de entrada e o fluxo mínimo de pareamento ficam disponíveis. O navegador gera uma chave ECDSA P-256 não exportável, guardada no IndexedDB do próprio navegador, e prova origem e desafio temporário. Há um único pedido de pareamento pendente por vez, expirando em 90 s, com código de oito caracteres conferido nas duas telas; só a aprovação explícita no desktop libera acesso. Recusa ou expiração não concedem acesso.
- Autorizações são individuais, vinculadas ao perfil e guardadas em arquivos próprios (`web-devices`) ao lado das preferências, não em `projects.json`. Revogar remove a autorização do dispositivo e invalida sessões, WebSockets, respostas e envios ou reservas pendentes vinculados àquela concessão. Reaparear não recupera uma concessão antiga. Instâncias que compartilham o perfil observam as mudanças.
- Credenciais permanentes não entram em URL, QR Code, logs, cache do service worker ou configurações abertas. Sessões têm validade limitada e são vinculadas à origem.
- Toda consulta e ação valida origem, host, identidade e autorização; o WebSocket exige o token na primeira mensagem e revalida a autorização durante a conexão. Cabeçalhos de Funnel e requisições cross-site são recusados, e os recursos estáticos recebem CSP restritiva.
- A API expõe apenas ferramentas configuradas e operações definidas. Não há comando genérico do sistema, alteração de configurações ou credenciais, executável arbitrário, caminho absoluto, travessia ou parâmetro Git fornecido pelo cliente. Conteúdo de arquivos, respostas de agentes, Markdown, diffs e saída do terminal são dados, não código executável no navegador. O pareamento avisa que o terminal executa comandos com as permissões da conta do Windows; o explorador restrito não isola o shell, e o acesso remoto não muda políticas do agente nem concede acesso completo.

## Contrato e consistência

- A API é versionada como v1. HTTP é usado para catálogos, históricos paginados, arquivos, Git, criação de sessão, mensagens, interrupção e respostas; um WebSocket autenticado por cliente ativo entrega assinaturas, eventos, grade e entrada ou redimensionamento do terminal.
- Operações endereçam instância, projeto ou worktree, aba, painel e geração da sessão. O servidor resolve os identificadores e rejeita alvos removidos, gerações antigas e respostas atrasadas; nunca redireciona uma ação para o foco atual. Criar uma aba remota não troca o projeto, a aba ativa nem o foco do operador local. Listar abas inclui pastas em segundo plano sem retomar sessões pendentes; não se cria trabalho em worktree em remoção.
- Criações, envios e respostas usam identificadores de operação para deduplicação numa janela limitada de reconexão. O cliente distingue envio solicitado, aceito, recusado, cancelado e sem confirmação. Entrada de terminal e ações sem resultado determinável não são repetidas automaticamente; após perder a confirmação, é preciso reconciliar e decidir explicitamente.
- O cliente recebe um estado inicial limitado e eventos ordenados. Lacuna de sequência, reconexão ou mudança de instância força nova leitura em vez de aplicar eventos antigos. Apenas a última seleção ainda válida é recuperada. Abrir ou acompanhar uma sessão pelo Phoenix Web não marca como lidos os avisos locais do desktop.
- Dois dispositivos autorizados podem acompanhar o mesmo painel; a presença de clientes e observadores é informada sem dar controle exclusivo.

## Chat, terminal e abas

- O Phoenix Web reutiliza os adaptadores e modos de Codex, Claude Code, Oh My Pi e OpenCode e expõe só as ações aceitas pela sessão. Comandos locais do desktop não são confundidos com comandos do agente.
- O Markdown das respostas é convertido em elementos por `Markdown.svelte`, sem inserir HTML do agente: marcação HTML aparece como texto, só links HTTP(S) são clicáveis e imagens viram links.
- A conversa compartilha mensagens, código, ferramentas, tarefas, subagentes, perguntas, opções e contexto quando o agente os fornece. O histórico é paginado; não há promessa de recuperar o que o agente ou a IDE não restauraram.
- A mensagem em trânsito fica separada do rascunho local. Ela é confirmada no histórico uma única vez quando o adaptador aceita; recusa preserva o texto. Um cliente não substitui o rascunho não enviado de outro.
- **Enviar após este turno** cria uma única reserva visível e cancelável por sessão e turno, guardada na IDE e não na conexão do celular. Ela é enviada uma vez após conclusão bem-sucedida, com a mesma sessão pronta, sem pergunta pendente e com autorização válida. Cancelamento, falha, encerramento, substituição da sessão, revogação ou desligamento do acesso cancelam a reserva; ela não persiste entre reinicializações.
- Respostas a perguntas e aprovações validam a pergunta atual e sua identidade antes de enviar. Se o desktop, outro cliente ou o agente já resolveu ou retirou o pedido, a interface apenas se atualiza. Interromper um turno não fecha a aba.
- O terminal usa a grade Alacritty da sessão ConPTY existente. O servidor retém no máximo um quadro por painel assinado, transmite linhas alteradas e entrega histórico sob demanda; não mantém segundo scrollback nem abre outro terminal. Entrada, colagem limitada a 64 KiB por vez, teclas auxiliares e interrupção seguem a semântica do Phoenix. Entrega da entrada não significa conclusão de comando; atenção usa campainha e saída reais do processo e chega ao Phoenix Web também para abas e projetos em segundo plano, sem depender do foco do desktop.
- O ajuste ao celular pode redimensionar temporariamente o mesmo painel para a grade da tela remota, seguindo rotação e teclado, com um único dono vinculado ao WebSocket. O tamanho local é restaurado ao sair do painel, ao desconectar ou ao liberar o ajuste, e a grade móvel nunca semeia uma aba nova nem um processo reiniciado. **Ajustar à largura** é apenas visual e não redimensiona a sessão.
- Criar aba usa o mesmo lançamento nativo de PowerShell ou agente. A resposta devolve a identidade da aba separada do resultado do prompt inicial. No Chat, o prompt aguarda prontidão e confirmação do protocolo; no Terminal, só é enviado após confirmação explícita de uma sessão pronta, sem temporizador que digite em pedidos de login ou autorização. A aba criada permanece no desktop se a conexão cair e não é duplicada ao recuperar a criação.

## Arquivos e Git

- Caminhos são relativos à raiz do projeto selecionado e passam pela proteção existente de componentes, links e junctions. Nenhum caminho absoluto, travessia ou alvo especial é aceito. Na lista Git do modo remoto, alterações da worktree cujo caminho atravessa link ou junction são omitidas, sem esconder arquivos normais em edição ou submódulos; a abertura do diff fixa o caminho durante a leitura do Git para não seguir um link trocado no meio da operação, e a contagem de alterações lê pelo mesmo mecanismo protegido do explorador.
- O visualizador remoto mostra a versão salva e informa se há rascunho local, sem transmitir o rascunho. Diretórios expandem sob demanda; os limites do visualizador são reaproveitados (UTF-8 até 1 MiB, prévia inicial de 16 KiB acima disso e limites de imagem existentes). Truncamento, binário, arquivo removido ou indisponível são sinalizados; prévias não executam conteúdo ativo.
- O Git remoto expõe o estado e as comparações da worktree inteira, mesmo quando o projeto cadastrado é uma subpasta, e a interface identifica esse alcance como **Worktree inteira**. A comparação parte de uma alteração ou commit reconhecido pelo servidor; não amplia o acesso do explorador pelo diff. O limite é de 4 MiB ou 64 mil linhas por comparação, com distinção para binário, comparação excessiva, pasta fora do Git e erro do Git.
- A listagem pode ser reaproveitada enquanto o inspetor está aberto e é invalidada por mudanças observadas em toda a worktree, inclusive fora da subpasta cadastrada; arquivos e patches não são cacheados. A interface remota não prepara, descarta, commita, faz push nem edita arquivos; essas mutações continuam no desktop, no terminal ou no agente. Leituras funcionam com o desktop minimizado ou em outro projeto, sem abrir o inspetor nativo, e respostas atrasadas de um contexto anterior são descartadas.

## PWA e atualização

- O manifesto tem identidade e URL inicial estáveis e ícones de 192 e 512 pixels, além dos ícones Apple. A instalação e o uso remoto dependem de HTTPS válido e Tailscale conectado nos dois dispositivos.
- O service worker guarda apenas os recursos estáticos versionados da interface (HTML, scripts, estilos, fontes e ícones). Nunca armazena conversas, comandos, arquivos, diffs, respostas autenticadas ou credenciais. Sem conexão, o cliente impede ações e não cria fila offline.
- Ao atualizar a IDE, o cliente compara a versão do build com o servidor e exige recarga antes de continuar. Um rascunho aberto não é descartado silenciosamente.

## Ociosidade e recursos

- **Desativado:** sem listener, runtime dedicado, processo Serve ou tarefa de sincronização. **Ocioso:** servidor e publicação disponíveis, sem clientes autenticados e sem processamento de conteúdo remoto. **Conectado:** metadados e atenção relevantes. **Transmitindo:** conteúdo incremental apenas dos recursos assinados.
- Sem assinantes, não há consulta Git, varredura de pastas, observador exclusivo do inspetor, serialização de conversa, cópia de grade, snapshot, sondagem repetida da CLI nem fila de transmissão. A produção é compartilhada por painel e recurso; atualizações são agrupadas, filas são limitadas e um cliente lento é desconectado sem bloquear o desktop ou os outros clientes. Confirmações e perguntas não são descartadas silenciosamente.
- Com a PWA oculta, o cliente não mantém assinaturas nem reconexões; ao voltar, reconecta com espera progressiva limitada, relê o estado e não repete comandos. O servidor encerra conexões sem resposta e remove assinaturas e buffers sem consumidores.
- O acesso remoto não suspende agentes nem trabalho normal da IDE. As metas propostas de recurso e tempo e as verificações pendentes estão em [Verificação no Windows](testes.md#phoenix-web).

## Fora do escopo

- Aplicativos nativos ou publicação em lojas, serviço em nuvem, contas próprias, instalação automática do Tailscale, acesso público via Funnel ou transmissão de tela.
- Servidor independente com o Phoenix fechado, execução offline e notificações push com a PWA encerrada.
- Editor remoto, escrita direta pela árvore, preparação, descarte, commit, push ou merge pela interface web, configuração remota da IDE, administração de credenciais, concessão de acesso completo e cadastro arbitrário de pastas.
