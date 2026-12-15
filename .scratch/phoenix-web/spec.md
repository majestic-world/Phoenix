# Phoenix Web — acesso remoto privado à IDE

Status: ready-for-agent

## Problem Statement

Quem deixa um agente trabalhando no Phoenix precisa voltar ao computador para conferir o progresso, responder a uma pergunta, revisar um diff ou iniciar outra tarefa. Uma sessão pode ficar parada à espera de uma resposta mesmo com o usuário disponível pelo celular. Um aplicativo nativo separado exigiria distribuição e manutenção em duas lojas e ainda não atenderia ao acesso por outro computador.

O usuário quer operar as sessões reais da IDE por uma interface adaptada ao dispositivo, sem publicar o computador na internet e sem pagar continuamente, em memória, processamento e banda, pelo acesso remoto quando ninguém está conectado.

## Solution

Em **Preferências → Acesso remoto**, o usuário ativa o Phoenix Web. A IDE abre um servidor local, configura o Tailscale Serve para encaminhar uma URL HTTPS privada à porta escolhida e mostra os dois endereços. O usuário pode abrir o endereço local no próprio computador ou acessar o privado em outro dispositivo conectado à rede Tailscale. Na primeira utilização, autoriza o navegador ou a PWA no desktop.

A mesma interface funciona no navegador de um computador e como PWA instalada no Android e no iOS. Ela permite consultar projetos, acompanhar sessões, ler arquivos e diffs, interagir com terminais e chats e abrir novas abas. Não transmite a tela. As sessões continuam no computador mesmo se o celular perder a conexão. Sem clientes, a IDE permanece acessível sem preparar atualizações remotas.

## User Stories

### Ativação e acesso privado

1. Como usuário do Phoenix, quero que o acesso remoto comece desligado, para que a IDE não abra um serviço sem minha escolha.
2. Como usuário do desktop, quero ativar o Phoenix Web pelas Preferências, para não configurar um servidor à parte.
3. Como usuário que já executa servidores locais, quero que o Phoenix escolha a primeira porta disponível a partir de 3000, para não interromper meus outros projetos.
4. Como usuário do computador principal, quero abrir e copiar a URL local indicada pela IDE, para usar a interface web inclusive sem o Tailscale disponível.
5. Como usuário do Tailscale, quero que a IDE configure a publicação privada e mostre a URL HTTPS efetiva, para não precisar executar comandos manualmente.
6. Como usuário do celular, quero escanear um QR Code com o endereço remoto, para não digitar o nome completo do computador.
7. Como usuário que já publica outros serviços, quero que o Phoenix preserve as configurações existentes, para não interromper nem expor outro aplicativo.
8. Como usuário sem acesso remoto disponível, quero distinguir instalação ausente, desconexão, autorização pendente, conflito e falha de publicação, para corrigir o problema e tentar novamente.
9. Como usuário frequente, quero optar por iniciar o recurso com a IDE, para poder sair do computador sem repetir a ativação.
10. Como usuário de várias instâncias, quero saber qual instância estou acessando, para não enviar comandos a outra janela ou perfil.
11. Como usuário do desktop, quero desligar o acesso ou sair da IDE, para interromper a publicação e as conexões daquela instância.

### Autorização

12. Como proprietário do computador, quero autorizar o primeiro acesso no desktop antes de revelar dados, para que o simples conhecimento da URL não conceda controle.
13. Como usuário recorrente, quero que um dispositivo autorizado possa se reconectar enquanto sua autorização for válida, para não precisar estar ao lado do computador a cada uso.
14. Como proprietário, quero distinguir dispositivos autorizados de clientes conectados neste momento, para saber quem tem acesso e quem está usando a IDE.
15. Como proprietário, quero revogar um dispositivo individualmente, para bloquear seu acesso atual e futuro sem desconectar os demais.
16. Como usuário, quero ser avisado de que controlar o terminal permite executar comandos com minhas permissões no Windows, para decidir conscientemente se confio no dispositivo.

### Navegação e acompanhamento

17. Como usuário remoto, quero consultar projetos, workspaces, worktrees e branches, para identificar o contexto correto de trabalho.
18. Como usuário com vários projetos, quero ver as sessões da pasta atual e das demais pastas abertas, para localizar agentes sem trocar o projeto exibido no desktop.
19. Como usuário do terminal, quero identificar cada painel de uma aba dividida, para enviar entrada ao processo correto.
20. Como usuário remoto, quero distinguir uma sessão em inicialização, em execução, aguardando resposta, encerrada ou ainda não retomada, para não confundir uma conversa salva com um processo ativo.
21. Como usuário que acompanha vários agentes, quero uma central de atenção com pedidos de resposta, conclusões, falhas e avisos de terminal, para priorizar onde preciso intervir.
22. Como usuário que alterna entre dispositivos, quero reconhecer outra conexão acompanhando a sessão, para evitar intervenções simultâneas por engano.
23. Como usuário remoto, quero retornar à última sessão consultada se ela ainda existir, para retomar meu trabalho rapidamente.

### Agentes e terminal

24. Como usuário de Codex, Claude Code, Oh My Pi ou OpenCode, quero ler a conversa já aberta e acompanhar novas respostas, para continuar a mesma sessão sem iniciar outro agente.
25. Como usuário do chat, quero consultar mensagens anteriores progressivamente e copiar respostas, para revisar o contexto sem baixar todo o histórico na abertura.
26. Como usuário de agentes, quero ver ferramentas, alterações de código, tarefas, subagentes e consumo de contexto quando informados, para entender o progresso real do trabalho.
27. Como usuário do chat, quero enviar texto e comandos aceitos pelo agente, para orientar o próximo passo sem alterar o rascunho do desktop.
28. Como usuário do chat, quero saber se um envio foi solicitado, aceito, recusado ou ficou sem confirmação, para não perder texto nem duplicar uma ação.
29. Como usuário de um agente ocupado, quero reservar e cancelar uma próxima mensagem, para dar continuidade ao trabalho sem interromper o turno atual.
30. Como usuário de um agente, quero responder a perguntas e permitir ou recusar a operação apresentada, para desbloquear o trabalho sem alterar permissões gerais.
31. Como usuário de um agente, quero interromper um turno e acompanhar o resultado da interrupção, para corrigir a direção do trabalho sem fechar a conversa.
32. Como usuário do terminal, quero acompanhar a grade, as cores, o cursor e o histórico do processo real, para interagir inclusive com agentes em modo Terminal.
33. Como usuário do celular, quero digitar, colar, copiar e usar Esc, Tab, Ctrl, Alt, setas, Enter e Ctrl+C, para operar programas interativos com o teclado virtual.
34. Como usuário do desktop, quero que a visualização remota preserve a dimensão do terminal, a seleção de abas e o foco local, para continuar trabalhando em paralelo.
35. Como usuário remoto, quero abrir uma aba de PowerShell ou de agente no projeto e na worktree escolhidos, para iniciar trabalho sem voltar ao computador.
36. Como usuário de agentes, quero escolher Chat ou Terminal e informar um prompt inicial opcional, para iniciar uma tarefa em uma única operação quando o agente estiver pronto.
37. Como usuário que perdeu a conexão durante a criação, quero reencontrar a aba já criada e identificar o estado do prompt, para não criar outra sessão nem enviar a tarefa duas vezes.
38. Como usuário do desktop, quero reencontrar as abas criadas remotamente mesmo após a desconexão do celular, para continuar o trabalho na IDE nativa.

### Arquivos e Git

39. Como usuário remoto, quero expandir somente os diretórios que escolhi, para navegar em projetos grandes sem carregar toda a árvore.
40. Como usuário remoto, quero ler o arquivo salvo com números de linha e destaque de sintaxe, copiar conteúdo e caminhos relativos e identificar rascunhos locais não salvos, para saber qual versão estou consultando.
41. Como usuário remoto, quero visualizar imagens compatíveis e receber avisos de arquivo binário, truncado, removido ou indisponível, para não confundir uma prévia incompleta com o arquivo inteiro.
42. Como usuário de Git, quero ver a branch, as contagens e as alterações preparadas, não preparadas e commitadas na branch, para revisar o trabalho do agente.
43. Como usuário de Git, quero abrir o diff de um arquivo e consultar commits sob demanda, para conferir o que mudou na worktree correta.
44. Como usuário que cadastrou uma subpasta, quero reconhecer quando a comparação abrange a worktree inteira, para entender por que há alterações fora daquela subpasta.
45. Como usuário sem repositório ou sem projeto aberto, quero ver esse estado claramente, para não confundir ausência de dados com uma falha de conexão.

### PWA, continuidade e economia

46. Como usuário de Android ou iOS, quero instalar o Phoenix Web a partir do navegador e abri-lo pela tela inicial, para dispensar um aplicativo de loja.
47. Como usuário de celular, tablet ou desktop, quero uma interface que se adapte ao espaço, à orientação e ao teclado, para conseguir navegar e enviar mensagens sem controles encobertos.
48. Como usuário da PWA, quero continuar utilizando o mesmo endereço quando somente a porta local mudar, para não precisar reinstalar o aplicativo.
49. Como usuário em deslocamento, quero distinguir perda de rede de agente ocioso e recuperar o estado ao voltar do segundo plano ou mudar de rede, para continuar sem repetir comandos.
50. Como usuário com conexão limitada, quero receber o conteúdo detalhado somente do que estou vendo, para não consumir banda com outras sessões.
51. Como usuário do Phoenix, quero que o trabalho exclusivo da interface remota cesse quando o último cliente sair, para preservar memória e capacidade de processamento sem encerrar meus agentes.
52. Como usuário que atualizou a IDE, quero que a PWA carregue uma interface compatível com o servidor atualizado, para evitar operar sessões com um cliente desatualizado.

## Implementation Decisions

### Responsabilidades e empacotamento

- A instância do Phoenix para Windows é a fonte de verdade. O Phoenix Web é uma interface de controle da mesma IDE, não um segundo gerenciador de processos. Cada publicação identifica uma instância e um perfil; não agrega outras instâncias.
- Usar um servidor HTTP e WebSocket em Rust, com Axum e Tokio sob demanda. Incorporar os recursos estáticos por rust-embed. A distribuição deve funcionar apenas com o executável instalado, sem diretório web adjacente, Node.js, servidor externo ou CDN.
- Usar Svelte 5, TypeScript, Vite e CSS responsivo como base recomendada para a interface estática. Integrar compilação incremental aos fluxos de desenvolvimento, verificação, build rápido, distribuição e publicação. Diferenciar recursos de depuração dos incorporados na distribuição e falhar claramente se a distribuição não puder incorporar uma versão válida.
- Manter rede, serialização, leituras de disco, operações Git e supervisão da CLI fora da thread da interface nativa. Uma ponte de mensagens tipadas e limitadas encaminha ações ao controlador da IDE. Entidades GPUI permanecem na thread apropriada.
- Reaproveitar os pontos atuais de processamento de eventos do chat e do terminal. Não adicionar um consumidor concorrente às filas da interface nativa. Produzir dados para distribuição somente quando houver interessados, sem manter um segundo histórico completo.

### Preferências, servidor e Tailscale

- Adicionar a quinta seção de Preferências, **Acesso remoto**, preservando a navegação e a rolagem das demais seções. Mostrar estado local e remoto separadamente, porta, endereços, ações de abrir/copiar, QR Code da URL privada, dispositivos e diagnósticos com nova tentativa.
- Começar desativado em perfis novos e existentes. A opção de inicialização automática é explícita, desligada por padrão e distinta de uma ativação manual. Informar quando uma parada manual vale apenas até a próxima inicialização. Não compartilhar credenciais entre perfis nem registrar segredos no arquivo comum de preferências.
- Abrir exclusivamente em 127.0.0.1. Tentar a porta 3000 e seguir em ordem crescente, sem pular 3002, até conseguir reservar o próprio socket de serviço. Tratar indisponibilidade de porta separadamente de falhas gerais de inicialização. Não entrar em laço infinito, bloquear a janela nem anunciar uma porta sem servidor ativo. Não aceitar publicação preexistente incompatível ou pública que encaminhe tráfego à porta escolhida.
- Detectar a CLI do Tailscale, o estado da conexão e a configuração de publicação. O Phoenix gerencia o Serve, não o login, a instalação, as regras administrativas da rede ou a habilitação silenciosa de certificados. Orientar o usuário quando MagicDNS, HTTPS, permissões ou consentimento forem necessários.
- Executar o Tailscale Serve como proxy HTTPS privado para a porta local efetiva, sem janela de console, com processo supervisionado e vida vinculada à instância. Não usar Funnel, publicação persistente independente da IDE, reset global ou alteração de regras de rede.
- Preferir HTTPS na porta 443. Preservar serviços e instâncias existentes; em conflito, procurar outra porta HTTPS disponível e compatível e reutilizar a escolha enquanto for segura. Se não for possível publicar de modo privado e isolado, permanecer apenas localmente e explicar o conflito. Evitar disputas entre inicializações simultâneas e verificar a publicação efetiva antes de anunciá-la.
- Obter a URL real do Serve, incluindo porta quando não padrão. A origem remota não depende da porta HTTP interna. Distinguir uma URL de autorização administrativa de uma URL de acesso. Uma mudança inevitável de nome ou porta externa deve ser comunicada, pois pode exigir novo pareamento ou instalação.
- Se a CLI faltar, a rede cair ou a publicação falhar, preservar o servidor local e as sessões da IDE. Observar o encerramento do processo supervisionado e oferecer reconexão sem sondagens contínuas pela CLI. Ao parar, bloquear novas ações, fechar conexões, retirar somente a publicação própria e liberar porta, tarefas e buffers. Uma saída cancelada da IDE não deve desligar o serviço.

### Confiança e autenticação

- Considerar não confiáveis tanto páginas de terceiros abertas no computador quanto clientes da rede privada ainda não pareados. A rede Tailscale limita o alcance remoto; a autorização do Phoenix é independente. O endereço local também exige autorização para dados e ações.
- Antes do pareamento, disponibilizar somente a interface de entrada e o fluxo mínimo de autorização. Gerar pedido temporário de uso único, limitado em tentativas, com identificação e código de conferência no dispositivo e no desktop. Só a aprovação explícita na IDE libera acesso. Recusa, expiração ou reutilização não concedem acesso.
- Emitir autorização revogável individualmente e vinculada ao perfil. Proteger credenciais persistentes com mecanismos apropriados do sistema e do navegador, separando origens e instâncias. Nunca colocar credenciais permanentes em URL, QR Code, logs, cache do service worker ou configurações abertas. Permitir novo pareamento da PWA se a instalação não compartilhar armazenamento com o navegador.
- Validar destinatário, origem, autenticação e autorização nas consultas, ações e abertura do WebSocket; proteger ações contra requisições de outras páginas. Revalidar a autorização antes de aplicar ações pendentes. Revogação invalida conexões abertas, novas requisições e envios agendados daquele dispositivo em todas as instâncias que compartilhem a autorização.
- Não fornecer acesso genérico a comandos do sistema, configurações, credenciais ou executáveis arbitrários pela API. Aceitar somente ferramentas configuradas e operações definidas. Tratar conteúdo de arquivos, respostas de agentes, Markdown, diffs e saída do terminal como dados, não como código executável no navegador.
- Explicar no pareamento que um terminal autorizado pode executar comandos com as permissões da conta do Windows. Restringir o explorador não torna o shell isolado. Não conceder acesso completo, mudar políticas do agente ou aceitar permissões automaticamente por causa do acesso remoto.

### Contrato e consistência

- Versionar a API como v1. Usar HTTP para catálogos, históricos paginados, arquivos, Git, criação de sessão, envio de prompt, interrupção e resposta a perguntas. Usar um WebSocket autenticado por cliente ativo para assinaturas, eventos, grade e entrada interativa do terminal.
- Endereçar instância, projeto ou worktree, aba, painel e geração da sessão conforme a operação. Resolver identificadores no servidor. Uma aba pode conter vários painéis e um painel pode receber outro processo sem mudar de posição. Rejeitar referências antigas, alvos removidos e respostas atrasadas; nunca redirecionar para o foco atual.
- Consultar abas da pasta atual e das pastas mantidas em segundo plano. Não iniciar sessões pendentes de retomada apenas para listá-las. Criar no contexto escolhido sem trocar o projeto, a aba ativa ou o foco do operador local. Não iniciar trabalho em uma worktree em remoção.
- Usar identificadores de operação para deduplicar criações, envios e respostas durante uma janela limitada de reconexão. Distinguir recebimento, confirmação do agente, recusa, cancelamento e resultado desconhecido. Não repetir automaticamente entradas do terminal nem ações cujo resultado não possa ser determinado. Após perder a confirmação, reconciliar o estado e pedir decisão explícita antes de tentar novamente.
- Entregar um estado inicial limitado e eventos ordenados por sessão. Detectar lacunas ou mudança de geração e obter novo estado em vez de aplicar eventos obsoletos. Recuperar apenas a última seleção ainda válida do cliente. Abrir ou visualizar uma sessão remotamente não deve marcar como lidos os avisos locais por acidente.

### Chat, terminal e criação de abas

- Reutilizar os agentes Codex, Claude Code, Oh My Pi e OpenCode, os modos e as permissões configuradas no desktop. Expor apenas ações aceitas pela sessão. Não confundir comandos locais da interface nativa com comandos do agente.
- Compartilhar a conversa da aba, inclusive mensagens, código, ferramentas, perguntas, opções de resposta e indicadores de trabalho disponíveis. Carregar histórico por páginas e agregar fragmentos. Não prometer histórico que o agente ou a IDE não tenha restaurado.
- Separar a mensagem em trânsito do conteúdo atual do editor local. Confirmar no histórico uma única vez após aceite do adaptador, conservando o rascunho de origem quando houver recusa. Não substituir texto ou anexos não enviados de outro cliente.
- Os adaptadores atuais rejeitam um segundo turno simultâneo. Oferecer **Enviar após este turno** como ação explícita, com uma única reserva por sessão e turno, visível e cancelável. Recusar outra reserva sem sobrescrever a primeira. Não apresentar a reserva como intervenção imediata no turno atual.
- A reserva aceita fica na IDE, não na conexão do celular. Enviar uma única vez após conclusão bem-sucedida, quando a mesma sessão estiver pronta, sem pergunta pendente e com autorização válida. Cancelamento, falha, encerramento, substituição da sessão, revogação ou desligamento do acesso impedem disparo automático. Não persistir uma fila de comandos entre reinicializações.
- Interrupção não fecha a aba. Perguntas e aprovações devem refletir o pedido atual e suas opções reais. Validar a identidade e a revisão da pergunta; se outro cliente ou o desktop já respondeu ou o agente retirou o pedido, atualizar a interface sem responder novamente.
- Usar a grade Alacritty da sessão ConPTY existente. Transmitir dimensões, cursor, atributos e alterações de células ou linhas, com histórico sob demanda. Não abrir outro terminal, redimensionar o terminal nativo em função da tela remota ou mover a rolagem do desktop somente para visualização. Manter a semântica de teclado, colagem e interrupção do programa em execução.
- A entrada num terminal ativo vai ao painel selecionado mesmo durante trabalho, sem interpretar a saída como confirmação de conclusão. Usar os eventos reais de campainha e saída de processo para atenção. Distinguir entrega de entrada de conclusão de comando.
- Criar PowerShell ou agente com o mesmo mecanismo de lançamento nativo. Retornar a identidade da aba criada separadamente do resultado do prompt inicial. No Chat, aguardar prontidão e confirmação do protocolo. No Terminal, usar indicação confiável de prontidão quando disponível; se o programa não a oferecer, mostrar o prompt preparado e permitir confirmação explícita após o usuário ver a sessão pronta. Não injetar texto num pedido de login ou autorização por temporizador.

### Arquivos e Git

- Resolver diretórios e arquivos relativos à raiz do projeto selecionado usando a proteção já existente para componentes, links e junctions. Manter a proteção durante a leitura. Não aceitar caminhos absolutos, travessia, alvos especiais ou parâmetros Git arbitrários fornecidos pelo cliente.
- Ler a versão salva e indicar divergência de rascunho local sem transmitir o rascunho. Expandir diretórios sob demanda. Reutilizar os limites do visualizador: texto UTF-8 até 1 MiB, prévia inicial de 16 KiB acima disso e limites existentes para imagens. Não executar conteúdo ativo de prévias. Informar truncamento, formato incompatível e erros de leitura.
- Reutilizar o estado e as comparações do Git da worktree inteira, inclusive quando o projeto cadastrado for uma subpasta. Identificar esse alcance na interface. Resolver a comparação a partir de uma alteração ou commit reconhecido pelo servidor; não ampliar o acesso do explorador por meio do diff.
- Mostrar branch, estatísticas, alterações preparadas, não preparadas, novas, removidas, renomeadas e commitadas na branch. Buscar histórico e diff individual apenas quando solicitados. Respeitar o limite de 4 MiB ou 64 mil linhas por comparação. Diferenciar binários, comparação excessiva, pasta sem repositório e erro do Git.
- Compartilhar leituras recentes quando válidas e invalidar resultados afetados por mudanças. A visualização remota deve funcionar com o desktop minimizado ou em outro projeto, sem forçar a abertura do inspetor nativo. Descartar respostas tardias após troca de contexto.

### Interface e PWA

- Seguir a identidade do Phoenix, com Grafite como referência inicial. No celular, usar navegação inferior entre Projetos, Sessões, Arquivos e Git e uma área principal por vez. No tablet, usar lista recolhível. No desktop, combinar projetos, sessão e inspetor. Usar diff unificado em telas estreitas e oferecer comparação lado a lado em telas largas.
- Considerar orientação, áreas seguras, teclado virtual, foco, navegação por teclado, controles de toque, leitura por tecnologias assistivas e estados que não dependam apenas da cor. Disponibilizar a barra de teclas auxiliares no terminal móvel. Virtualizar listas extensas.
- Fornecer manifesto com identidade e endereço inicial estáveis, ícones de 192 e 512 pixels, ícone Apple e abertura independente. Orientar instalação no Chrome para Android e pelo menu de compartilhamento do Safari no iOS. O acesso remoto requer HTTPS válido e Tailscale conectado nos dois dispositivos.
- O service worker mantém somente recursos estáticos versionados e a tela de indisponibilidade. Não armazenar conversas, comandos, arquivos, diffs, respostas autenticadas ou credenciais no cache. Sem conexão, impedir envio de ações e não criar fila offline. Ao atualizar a IDE, renovar recursos e exigir versão compatível antes de aceitar ações, sem descartar silenciosamente um rascunho aberto.

### Ociosidade e recursos

- **Desativado:** sem listener, runtime dedicado, processo Serve ou tarefa de sincronização. **Ocioso:** servidor e publicação disponíveis, sem clientes autenticados e sem processamento de conteúdo remoto. **Conectado:** metadados e atenção relevantes. **Transmitindo:** conteúdo incremental somente dos recursos assinados.
- Sem interessados, não consultar Git, percorrer pastas, criar observadores exclusivos, serializar conversas, copiar grades, gerar snapshots, sondar repetidamente a CLI ou manter filas de transmissão. Não suspender trabalho normal da IDE, agentes ou uma ação explicitamente aceita que ainda esteja em andamento.
- Compartilhar produção por recurso entre clientes. Limitar filas por cliente, agrupar mudanças e substituir dados visuais superados por um novo estado consistente. Não descartar silenciosamente confirmações ou perguntas. Cliente lento não pode bloquear o desktop nem outros clientes.
- Suspender assinaturas detalhadas ao ocultar a PWA. Detectar perda silenciosa enquanto houver clientes, remover assinaturas e liberar buffers do último consumidor. Ao retornar, reconectar com espera progressiva limitada, recuperar o estado e não repetir comandos. Não manter reconexão contínua em segundo plano.
- Metas iniciais de validação propostas, não medições: até 1 MiB adicional de memória privada com o recurso desligado e 10 MiB em repouso ligado, contra uma build de referência equivalente; até 5 segundos para liberar recursos após desconexão detectada; até 60 segundos para detectar uma conexão abandonada; até 30 atualizações visuais por segundo no terminal remoto sob saída contínua. Sem clientes, exigir zero operações Git, serializações de grade e transmissões de conteúdo adicionais atribuíveis ao Phoenix Web.

## Testing Decisions

O usuário escolheu priorizar fluxos completos pelo navegador conectado ao Phoenix real, verificando os efeitos também no desktop. A fronteira principal é a experiência observável entre as duas interfaces. Usar testes diretos de API apenas para falhas, permissões, reconexão e limites difíceis de provocar pela interface. Não exigir uma suíte paralela de todo o contrato HTTP e WebSocket.

- **Ambiente:** seguir os cenários de janela já usados para projetos, PowerShell, Git, chat, permissões e carga, com executável real, perfil isolado, projetos e worktrees temporários e agentes locais de teste já existentes. Observar a página, a janela, o estado do repositório e as mensagens efetivamente recebidas pelo agente. Não testar nomes de componentes, quantidade de tarefas internas ou chamadas entre módulos como substituto do resultado.
- **Ativação e distribuição:** abrir a build instalada sem árvore de fontes ou Node.js. Testar recurso desligado, ativação manual, reinício com e sem início automático, porta 3000 livre, somente 3000 ocupada, 3000 e 3001 ocupadas e 3000 a 3002 ocupadas. Esperar respectivamente 3000, 3001, 3002 e 3003. Simular esgotamento e erro geral de abertura de forma limitada. Confirmar parada, liberação e nova ativação.
- **Publicação:** em ambiente privado de teste, conferir URL efetiva, acesso local sem Tailscale, CLI ausente, rede desconectada, consentimento HTTPS pendente, conflito com outro Serve, duas instâncias, perda do processo e encerramento normal e inesperado. Confirmar que não há acesso direto pela LAN, exposição pública ou alterações nos outros serviços. Reabrir a PWA após mudar apenas a porta local.
- **Autorização:** testar pedido negado, expirado e reutilizado, dispositivo não autorizado, origem indevida, revogação com WebSocket aberto, ação pendente e dois dispositivos autorizados. Verificar que o outro dispositivo continua funcionando e que dados privados não aparecem no cache, URL ou logs.
- **Sessões:** abrir duas worktrees e um terminal dividido, alternar o foco local enquanto o celular opera outra sessão e substituir o processo de um painel. Verificar destino, foco, rascunho e rejeição de identificadores antigos. Consultar sessões em segundo plano sem retomar conversas inativas. Repetir com janela minimizada.
- **Chat:** cobrir os quatro agentes nos modos suportados. Reaproveitar os cenários de rajada de fragmentos, perguntas, recusa, cancelamento e recuperação de rascunhos. Conferir resposta simultânea a uma pergunta pelo desktop e pelo celular, reserva concorrente, cancelamento da reserva, conclusão bem-sucedida, falha, perda de autorização e desconexão antes da confirmação. Cada ação aceita deve chegar no máximo uma vez ao alvo correto.
- **Terminal e criação:** conferir acentos, colagem multilinha, teclas auxiliares, Ctrl+C, cursor, cores, histórico e saída contínua sem alterar a geometria local. Criar uma aba com e sem prompt, testar inicialização lenta, programa ausente, login interativo, recusa de envio e perda de conexão após criação. Confirmar que a aba continua no desktop e não é duplicada.
- **Arquivos e Git:** usar duas worktrees com versões diferentes do mesmo caminho, uma subpasta cadastrada, mudanças preparadas e não preparadas no mesmo arquivo e mudança de projeto durante leitura lenta. Comparar com os dados do disco e do Git. Cobrir arquivo removido, rascunho local, links, junctions, binários, limites de texto, imagem e diff, pasta sem repositório e ausência de projeto. Confirmar que visualização não altera arquivos ou índice.
- **PWA real:** instalar e abrir no Android e no iOS, testar pareamento no contexto instalado, teclado virtual, rotação, tela bloqueada, segundo plano, perda de rede, troca entre Wi-Fi e rede móvel, atualização do Phoenix e retorno à última sessão. Validar também tablet e navegador desktop. Emulação de tamanho no Windows não substitui Safari em iOS real.
- **Desempenho:** comparar na mesma máquina e com a mesma carga o recurso desligado, ocioso, conectado sem painel, chat em transmissão, terminal intenso, dois clientes interessados no mesmo alvo, cliente lento e retorno ao repouso. Medir CPU, memória privada, tráfego, operações Git e tempo de liberação. Separar o custo do Tailscale e dos processos dos agentes. Verificar que ciclos sucessivos não acumulam memória e preservar as metas nativas de início a quente, eco de tecla e troca de aba.

## Out of Scope

- Aplicativos nativos, publicação em lojas, serviço em nuvem, contas próprias, instalação automática do Tailscale, acesso público ou transmissão da tela.
- Servidor independente para uso com o Phoenix fechado, execução de comandos offline ou notificações push com a PWA encerrada.
- Editor remoto, escrita direta pela árvore de arquivos, preparação, descarte, commit, push, merge ou outras mutações pela interface Git. Essa exclusão não restringe o que o usuário autorizado consegue fazer pelo terminal ou pelo agente.
- Configuração remota da IDE, administração de credenciais, alteração de acesso completo, cadastro arbitrário de pastas, controle do navegador nativo da IDE ou agregação de várias instâncias em uma só interface.
- Promessa de inserir uma mensagem em um turno já iniciado quando o protocolo do agente não oferece essa capacidade. A reserva para o próximo turno e a interrupção explícita cobrem esse caso.

## Further Notes

- O computador precisa permanecer ligado e o Phoenix em execução. O acesso remoto depende da rede privada, de suas regras de acesso e de HTTPS válido. A emissão de certificados pode registrar o nome DNS do computador em registros públicos de transparência de certificados; isso não torna o serviço público. Orientar o usuário antes do consentimento.
- Ordem recomendada: servidor local e empacotamento; preferências e ciclo de vida; pareamento antes da publicação remota; integração com Serve; ponte e catálogo; interface responsiva e instalação; chat, terminal e criação; arquivos e Git; validação integrada, desempenho e distribuição. Aplicar limites e ociosidade em cada fluxo desde o início.
- Atualizar a documentação de preferências, acesso privado, instalação, compilação e testes e registrar a entrega no changelog da versão vigente quando a funcionalidade for implementada. Esta especificação não publica uma versão nem cria tickets de implementação.
- Referências: [Tailscale Serve](https://tailscale.com/docs/features/tailscale-serve), [CLI do Serve](https://tailscale.com/docs/reference/tailscale-cli/serve), [HTTPS e MagicDNS](https://tailscale.com/docs/how-to/set-up-https-certificates), [instalação de PWAs](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Making_PWAs_installable) e [RustEmbed](https://docs.rs/rust-embed/latest/rust_embed/trait.RustEmbed.html).
