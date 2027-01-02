# Changelog

## 0.28

### Aparência
- Na barra de título, o nome da configuração de execução fica alinhado aos ícones ao lado.
- O ícone de execução não gira mais: enquanto a tarefa roda, o ícone e o nome dela ficam verdes na barra de título e em **Tarefas**.

## 0.27

### Aparência
- Na barra lateral, **Preferências** mostra a versão do Phoenix no lugar do atalho. `Ctrl+,` continua abrindo as preferências.
- A versão aparece sem o zero final: `0.27` em vez de `0.27.0`. Versões de correção, como `0.27.1`, aparecem completas. Vale também para as **Preferências** e o aviso de atualização.
- As abas e os botões do topo subiram para a barra de título, ao lado de minimizar, maximizar e fechar, e o conteúdo ganhou o espaço que ficava vazio. Com o painel lateral aberto, a divisória dele sobe até a barra e separa as abas das ferramentas. Os espaços livres da barra continuam arrastando a janela. Em janelas estreitas, as abas ficam abaixo da barra de título, como antes.
- A barra que redimensiona **Arquivos** e **Git** tem sempre a mesma altura, com ou sem o mouse em cima, e não mostra mais a dica ao passar o mouse.
- Em **Preferências → Skills**, a lista ficou mais limpa: as skills se dividem em **Precisam de atenção**, **Instaladas** e **Disponíveis**, cada uma com um ícone de estado e a descrição em uma linha. Clique em uma skill para ler a descrição inteira.

### Phoenix Web
- O acesso pelo navegador e pelo celular acompanha o novo visual do app: barra lateral em uma cor só do topo ao rodapé, paleta do tema **Grafite**, campos e botões sem contorno, e ícones na lateral direita para abrir **Arquivos** e **Git**.
- Os projetos aparecem na mesma ordem do computador, agrupados por workspace, com a cor ou a imagem que você escolheu. Projetos sem worktrees adicionais ocupam uma linha só, com a branch à direita.
- **Nova sessão** fica no topo da barra lateral, e a tela inicial mostra o terminal e os agentes em uma lista compacta.
- No chat, as respostas mostram Markdown completo, com código destacado e botão para copiar. Raciocínios, ferramentas e alterações de código ocupam uma linha e abrem com um toque. Um chat novo sugere três pontos de partida, e um botão leva de volta ao fim da conversa.
- **Arquivos** usa os mesmos ícones por tipo do computador, e **Git** separa as alterações por seção, com a letra e a cor de cada status.

### Terminal
- O botão direito do mouse cola a área de transferência no terminal, como nos terminais do Linux. Vale para texto e imagens, com a mesma revisão de várias linhas do `Ctrl+V`.
- Arraste um arquivo ou uma pasta da árvore para o terminal para mencioná-lo ao agente com `@caminho`, sem enviar a mensagem. Com vários itens selecionados, todos vão juntos. No PowerShell, entra só o caminho.

## 0.26

### Chat
- As respostas mostram Markdown completo: listas, tabelas, citações, links e código com destaque de sintaxe. Cada bloco de código tem um botão para copiar.
- O texto de mensagens, respostas, raciocínios e saídas de ferramentas pode ser selecionado e copiado.
- Links para arquivos do projeto abrem em uma aba do Phoenix, e links da web abrem no navegador.
- Você pode escrever enquanto o agente trabalha: `Enter` põe a mensagem em uma fila acima do campo, e cada uma sai ao fim de um turno. Dá para editar ou remover as mensagens da fila. Se o turno falhar ou for interrompido, a fila fica em pausa até você clicar em **Enviar agora**.
- No campo de mensagem, `Esc` interrompe o agente, e `↑` e `↓` percorrem as mensagens já enviadas.
- Ao enviar, a mensagem entra na conversa na hora, com **Trabalhando há…**, e o campo fica livre para a próxima. Se o agente recusar o envio, ela volta para o campo.
- Em janelas largas, a conversa e o campo de mensagem ocupam até 1120 px, em vez de 780.
- O campo de mensagem cresce com o texto, até 12 linhas.
- Ao rolar para cima, um botão leva de volta ao fim da conversa.
- No Codex e no Claude Code, cada ferramenta ocupa uma só linha, com o que foi feito e o resultado dentro dela, em vez de linhas separadas com códigos internos.
- A aba do chat mostra o ícone do agente, como as abas de terminal, no lugar do balão genérico.
- Um chat novo sugere três pontos de partida. Clicar em um preenche o campo, sem enviar.
- Os pedidos de aprovação aparecem em um cartão alinhado ao campo de mensagem, e as respostas não repetem mais o nome do agente.

### Skills
- A nova skill **win-ui-like**, de uso manual, reúne a **gio-win-ui-like** e a **gpui-win-ui-like** em uma só: cria interfaces com a aparência do WinUI 3 no Windows 11 em Go e Gio ou em Rust e GPUI, e identifica a biblioteca pelo projeto. As duas antigas deixam de ser publicadas: instale a nova e remova as anteriores em **Preferências → Skills**.
- A nova skill **desktop-design** reúne a **gio-design**, a **gpui-design** e a **phoenix-gpui-design** em uma só, para apps em Go e Gio ou em Rust e GPUI. Ela traz as boas práticas comuns às duas bibliotecas e um guia curto para cada uma. As três antigas deixam de ser publicadas: instale a nova e remova as anteriores em **Preferências → Skills**.
- A **desktop-design** proíbe contorno, borda e anel em botões, campos e outros controles, e ensina a remover os que a biblioteca desenha sozinha. Antes, a orientação para GPUI ainda deixava uma linha em volta do controle com foco.
- O visual do Phoenix na **desktop-design** segue o novo design do app, com captura, cores e medidas atualizadas.
- Em **Preferências → Skills**, passar o mouse sobre a descrição de uma skill não abre mais uma dica com o texto completo por cima da janela.

### Projetos
- O menu de contexto de um workspace tem **Mudar cor dos projetos…**, que aplica a mesma cor a todos os projetos dele de uma vez, e **Restaurar cores padrão**, que volta todos à cor do tema.
- O menu de contexto de um projeto tem **Mudar ícone…**, que troca a letra por uma imagem (ICO, PNG, JPG, SVG, WebP e outros formatos), e **Restaurar ícone padrão**, que volta à letra. O Phoenix guarda uma cópia da imagem, então mover ou apagar o arquivo original não afeta o ícone.
- Na barra lateral, passar o mouse sobre um projeto ou uma worktree não abre mais a dica com a pasta e a branch.

### Arquivos
- A árvore de arquivos não mostra mais as linhas verticais nas pastas expandidas; o recuo indica o que está dentro de cada uma.

## 0.25

### Aparência
- A janela ficou mais limpa, no estilo do Claude Desktop e do Codex: sem a textura de pontos na barra lateral, sem contornos em volta dos painéis e dos botões do cabeçalho, e com o rodapé discreto. No tema **Alto contraste**, os painéis mantêm o contorno.
- **Nova sessão** e **Pesquisar** ficam no topo da barra lateral. Com a barra recolhida, os dois aparecem no cabeçalho.
- Novo workspace, adicionar vários projetos, expandir e recolher todos agora ficam no menu **⋯** ao lado de **Projetos**.
- As linhas de projetos e worktrees têm texto maior e ficam mais próximas, e a seleção usa só o fundo, também na árvore de arquivos.
- A tela de nova sessão pergunta o que criar no projeto aberto e mostra o terminal e os agentes em uma lista compacta.
- Um chat novo começa com a caixa de mensagem no centro; ela desce para o rodapé depois da primeira mensagem.
- Em janelas estreitas, o rodapé mantém a pasta e a branch visíveis: os valores de **Limites** saem primeiro e continuam no painel, a um clique.
- As **Preferências** abrem em uma janela sobre o projeto, no estilo do Claude Desktop: seções à esquerda, e cada opção em uma linha com o controle à direita. O conteúdo atrás continua lá ao fechar com `Esc`, no **X** ou clicando fora.
- **Procurar**, no topo das **Preferências**, encontra uma opção em qualquer seção, mesmo sem acentos.
- Os diálogos, a pesquisa de projetos e os painéis **Limites de uso** e **Recursos** perderam contornos e faixas: os campos e botões se destacam só pelo fundo.
- No painel **Git**, a mensagem de commit segue o visual da caixa do chat, as linhas têm cantos arredondados e texto maior, e as seções não têm mais divisórias.
- A barra lateral vai do topo ao rodapé em uma cor só, e todo o resto da janela (título, conteúdo, **Arquivos**, **Git** e a faixa de ícones à direita) usa uma única outra cor, sem molduras entre os painéis. Linhas finas separam o conteúdo da barra lateral e dos painéis da direita e, no modo **Split**, **Arquivos** de **Git**.
- O tema **Grafite** tem nova paleta, com cinzas escuros e próximos entre si, no estilo do Claude Desktop.
- Em **Limites**, no rodapé e no painel, o uso abaixo de 80% e o saldo disponível aparecem em verde. Um saldo zerado em dinheiro aparece em vermelho.
- No painel **Git**, a caixa de commit e os botões dela têm cantos menos arredondados, e **Enviar** mostra o cursor de mão.
- Na barra de título, o ícone da fênix ficou 20% menor, e os botões de minimizar, maximizar e fechar mostram o cursor de mão.
- A versão instalada saiu da barra de título e continua em **Preferências → Geral**.

### Acessibilidade
- Os painéis **Arquivos** e **Git** continuam disponíveis para leitores de tela enquanto o terminal ou o chat escrevem na tela.

### Projetos
- Na barra lateral, os projetos de um workspace têm um recuo menor, e uma linha discreta separa um workspace do outro e dos projetos sem workspace.
- Projetos sem worktrees adicionais ocupam uma única linha na barra lateral, com a branch à direita, e um clique já abre o projeto. A lista para expandir e recolher só aparece quando o projeto tem mais de uma worktree, inclusive logo após você criar uma.

## 0.24

### Atualização
- O aviso de atualização mostra o progresso do download em MB, em vez de bytes.

### Arquivos e Git
- **Arquivos**, **Git** e **Split** agora são ícones na lateral direita da janela, sempre visíveis, no lugar dos botões no topo do painel. Clique em um ícone para abrir o painel e clique de novo para recolhê-lo. O ícone do Git mostra quantas alterações ainda não foram commitadas.

### Abas
- As abas que não cabem na barra ficam em um menu à direita, com a quantidade, no lugar da barra de rolagem. Escolha uma para trazê-la de volta; a aba ativa está sempre visível. O botão fica âmbar se alguma aba do menu pede atenção.
- As abas mantêm distância dos botões do cabeçalho.

### Aparência
- A pesquisa de projetos tem textos, ícones e linhas maiores, caminhos alinhados à direita e espaço entre os resultados e a barra de rolagem.
- Os campos de texto dos diálogos destacam o foco pelo fundo, sem a borda branca, e os diálogos usam letras maiores.
- **Nova configuração** não mostra mais os botões de tarefas sugeridas: elas estão no painel **Tarefas**, e **Salvar como configuração…** parte de uma delas.
- O rodapé acompanha os cantos arredondados da área central, sem pontas para fora da borda.

### Skills
- **Preferências** tem a nova aba **Skills**, que mostra as skills publicadas pelo Phoenix, quais estão instaladas, quais têm atualização e quais faltam. Instale, atualize e remova por lá, uma a uma ou todas de uma vez. A instalação é global e inclui o Claude Code; se uma skill já instalada estiver faltando nele, a lista avisa e **Completar** resolve.

### Executar
- O novo painel **Tarefas**, na lateral direita, lista as tarefas de Make, Cargo, npm, Gradle, Maven e Ant encontradas na pasta, além das configurações que você salvou. Clique duas vezes para executar; pela linha ou pelo botão direito você também para, vê a saída, edita, remove ou salva a tarefa como configuração. Cada ferramenta tem ícone e cor próprios. No Gradle, **Carregar todas as tarefas** traz a lista completa do projeto, separada por grupo.
- O botão de executar mostra o nome do que vai rodar, sem a ferramenta (`build` em vez de `make build`), e ele e o `F1` repetem a última tarefa executada, inclusive as iniciadas pelo editor de Makefile. Adicionar uma configuração não troca mais o que o `F1` executa.
- O ícone de execução volta a girar durante toda a tarefa, mesmo com os efeitos de animação do Windows desligados, sem redesenhar a janela a cada passo.

## 0.23

### Arquivos
- Arquivos Go (`.go`) abertos pela árvore agora têm destaque de sintaxe.
- Mostrar um arquivo ou uma pasta no Explorador do Windows não fecha mais o Phoenix de forma inesperada.

### Erro crítico
- Se um erro interno fechar o Phoenix, uma tela mostra a mensagem, o local no código e a pilha de chamadas. Nela você copia o relatório, abre a pasta onde ele ficou salvo ou reabre o Phoenix. O instalador inclui o arquivo que dá nome às funções na pilha.

### Skills
- A skill **phoenix-readme** gera READMEs mais compactos: junta passos simples, traz as limitações para a seção de uso e deixa fora detalhes internos e casos raros, sem perder avisos e requisitos essenciais.
- A nova skill **inno-setup-creator** cria instaladores Windows com Inno Setup no estilo do Phoenix, sem tela de licença e com menos etapas: opções, progresso e conclusão. Ela procura o compilador nas pastas padrão, grava o caminho no Makefile e pergunta a você quando não o encontra.

## 0.22

### Skills
- A skill **phoenix-pipeline-deploy** e os comandos `make deploy` e `make deploy-preview` voltam a ter o visual anterior à migração para Node.js, com logo, cores, animação de progresso e o resultado de cada etapa na mesma linha. A saída do build só aparece quando há falha.

### Git
- O menu **⋯** do Git tem a opção **Descartar commits não enviados**, que volta a branch ao último commit que já está no remoto. O Phoenix mostra quantos commits serão descartados e pede confirmação; as alterações ainda não commitadas são mantidas.

## 0.21

### Arquivos
- Ao renomear um arquivo na árvore, só o nome fica selecionado. Use `Ctrl+A` se quiser trocar também a extensão.
- O Phoenix guarda novos rascunhos de recuperação na pasta temporária do Windows, sem criar `.phoenix-staging` nos projetos. Se um salvamento for interrompido, reabra o arquivo para ver o rascunho e salvar uma cópia sem substituir o original.

### Skills
- A skill **phoenix-pipeline-deploy** e os comandos `make deploy` e `make deploy-preview` do Phoenix passam a usar scripts `.mjs` com Node.js, sem depender do PowerShell nem mudar o formato exigido pelo atualizador.
- A skill **phoenix-start-repository** passa a incluir no `AGENTS.md` regras para código e comentários em inglês, respostas e descrições de commit em pt-BR, quando fazer commits e como usar singular e plural em contagens.
- A nova skill **gpui-design** orienta a criação e a revisão de interfaces desktop em Rust e GPUI, com referências visuais e um roteiro de verificação na janela real.
- A nova skill **gpui-win-ui-like** orienta a criação de interfaces em Rust e GPUI com a aparência do WinUI 3 no Windows 11. Inclui referências visuais de apps, controles e temas claro e escuro.
- A skill **phoenix-gpui-design** passa a proibir contornos, anéis de foco e bordas coloridas em campos, botões e outros controles. Foco e estado são mostrados por fundo, cor e cursor.
- A skill **phoenix-gpui-design** passa a exigir cursor de mão em todos os botões e outros elementos clicáveis.
- A skill **phoenix-gpui-design** passa a exigir a fonte Inter em todo texto da interface e tamanho mínimo de 13 px, inclusive em metadados.
- As skills **gpui-design**, **gpui-win-ui-like** e **phoenix-gpui-design** passam a exigir que todo campo de texto perca o foco ao clicar fora dele, evitando o cursor e o destaque de foco presos no input.
- A nova skill **gio-design** traz para apps em Go e Gio as mesmas orientações da **gpui-design**: composição guiada pela tarefa, referências visuais, as cinco regras de interface e o roteiro de verificação na janela real.
- A nova skill **gio-win-ui-like**, de uso manual, orienta a criação de interfaces em Go e Gio com a aparência do WinUI 3 no Windows 11, em temas claro e escuro, com as mesmas referências visuais da **gpui-win-ui-like**.

## 0.20

### Arquivos
- A árvore de arquivos tem ícones maiores para criar arquivos, criar pastas e atualizar a lista, com a mesma cor dos controles de **Projetos**.

### Git
- Imagens altas no diff agora podem ser roladas até o fim sem perder a proporção. Na comparação lado a lado, **Antes** e **Depois** rolam separadamente.
- A lista de arquivos do Git deixa espaço à direita para as adições, remoções e status não ficarem colados à barra de rolagem.

### Limites de uso
- O painel **Limites de uso** agora mostra se o DeepSeek está em horário de pico ou fora de pico, quando isso muda no seu horário local e quanto falta. O horário de pico é calculado pelo fuso de Pequim, de segunda a sexta, das 09:00 às 12:00 e das 14:00 às 18:00; fora dele o preço é metade. Feriados chineses não são considerados.

### Skills
- A skill **phoenix-readme** usa negrito sem fundo para destacar termos e rótulos nos READMEs.

## 0.19

### Terminal
- No Windows 10, Enter, Backspace, setas e atalhos voltaram a funcionar no terminal integrado, inclusive no PowerShell e no Oh My Pi. No Windows 11, o Phoenix continua usando o console do sistema.

### Limites de uso
- O painel **Limites de uso** agora também mostra o saldo do DeepSeek, consultado com o login que o Oh My Pi guarda, com a logo do DeepSeek. O saldo aparece no rodapé e no painel, e as consultas seguem o mesmo ciclo dos demais provedores; em **Preferências → Agentes → Limites de uso** dá para desligá-las.

## 0.18.2

### Phoenix Web
- O histórico do terminal usa a rolagem nativa do navegador. No celular, um arrasto de quase uma tela percorre várias telas de texto; no computador, a roda do mouse e o trackpad também navegam pelo histórico.

## 0.18.1

### Phoenix Web
- No celular, arraste o texto do terminal para baixo para ler as linhas anteriores. Arraste no sentido contrário ou toque em **Ao vivo** para voltar ao fim, sem mover a rolagem no computador.

## 0.18

### Terminal
- No desktop, o terminal agora exibe as imagens enviadas pelo Oh My Pi ao ler arquivos. Elas acompanham a rolagem da sessão.

### Phoenix Web
- Revogar um dispositivo ou desligar o acesso impede o envio de mensagens que ainda aguardam a confirmação das configurações do agente. Revogações simultâneas não restauram acessos anteriores.
- Se o projeto de uma nova sessão for removido, o Phoenix preserva o rascunho e pede outra escolha, sem enviar a tarefa para outra pasta.
- O chat recupera a mensagem inicial se o agente não confirmar o envio e cancela reservas quando o turno termina sem sucesso.
- Ferramentas e alterações de código continuam no histórico remoto depois da conclusão. Os controles de interrupção e reserva permanecem disponíveis durante respostas contínuas.
- O ícone do Phoenix Web na Tela de Início do iPhone agora tem contornos mais nítidos e fundo escuro até as bordas, sem a moldura branca.
- No celular, o terminal usa toda a área disponível e ajusta o mesmo painel no computador ao girar a tela ou abrir o teclado. Clique em **Restaurar desktop** para voltar ao tamanho da janela sem desconectar o celular. Ao sair do painel no celular, o tamanho local volta automaticamente.
- Com o campo de comando vazio, o botão **Enter** confirma o texto que já está no terminal, inclusive sugestões aceitas com **Tab**. Com um rascunho, o botão continua como **Enviar**.
- No chat, digite `/` para escolher comandos e skills do agente ou `@` para mencionar arquivos do projeto. O campo de comando do terminal também completa caminhos com `@`.
- No terminal, os atalhos `/` e `@` ativam a digitação direta para usar as sugestões do próprio programa. Toque em **Direto** para voltar ao rascunho.
- No iPhone, o app instalado usa a barra de status padrão do iOS e aproxima a marca e o estado da conexão do topo.
- No iPhone, o Phoenix Web acompanha a área visível ao abrir e fechar o teclado para manter o conteúdo e o campo de digitação na tela, sem exigir rolagem manual.
- Ao abrir uma sessão no Phoenix Web, o aviso sai da lista de atenção e da aba sem marcar o aviso como lido no computador. Perguntas continuam visíveis até serem respondidas.
- O terminal web centraliza a grade e o campo de comando, com a mesma fonte de 15 px do Phoenix. Use **Ajustar à largura** para preencher o painel sem redimensionar a sessão no computador.
- O Phoenix Web agora segue o tema Grafite da IDE, com worktrees agrupadas por projeto, abas compactas, ícones das ferramentas e painéis recolhíveis.
- Em **Preferências → Acesso remoto**, o pedido de acesso agora destaca o código e o botão verde **Autorizar dispositivo**. **Recusar** e **Revogar** aparecem em vermelho, e os avisos do Tailscale ficam separados do estado do servidor local.
- A lista e o diff do Git remoto não seguem junções para arquivos de fora da worktree.
- Instale o Phoenix Web na tela inicial do Android ou iOS e, se quiser, ative o início automático do servidor com a IDE.
- Leia arquivos salvos, veja imagens e compare as alterações e os commits da worktree sem editar o projeto pelo inspetor web.
- Controle o painel de terminal selecionado com teclado auxiliar no celular e consulte o histórico sem mover a rolagem no computador.
- Abra abas e converse com os agentes à distância. Responda perguntas, interrompa um turno ou deixe uma mensagem para depois da conclusão.
- Consulte projetos, worktrees, painéis e pedidos de atenção pelo navegador sem mudar a aba no computador.
- Conecte pelo endereço HTTPS privado do Tailscale ou pelo QR Code. Confira o código no computador antes de autorizar cada dispositivo e revogue acessos pelas Preferências.
- Em **Preferências → Acesso remoto**, ative a interface web incorporada e abra o endereço local indicado. O Phoenix escolhe uma porta livre a partir de 3000.

## 0.17

### Agentes
- O sino do cabeçalho reúne as sessões que pedem atenção, mesmo em outros projetos. Abas, projetos e worktrees também ganham um destaque âmbar. Clique em uma sessão da lista ou na notificação do Windows para voltar à origem.

### Arquivos
- O visualizador ajusta imagens à largura da aba sem distorção e permite rolar até a parte inferior quando elas não cabem na altura disponível.
- Na árvore de arquivos, **Ctrl+clique** seleciona itens separados e **Shift+clique** seleciona um intervalo. Com vários itens selecionados, a única ação disponível no menu é **Mover para a Lixeira**, que pede confirmação. A tecla **Delete** abre a mesma confirmação.

## 0.16

### Arquivos
- Makefiles ganharam realce de sintaxe e botões para executar alvos diretamente na margem do editor. Se houver alterações, o Phoenix salva o arquivo antes de executar.
- Em `.gitignore`, o editor sugere arquivos e pastas conforme você digita, inclusive em subpastas.
- Na árvore de arquivos, use **Colar** no menu do botão direito ou **Ctrl+V** para copiar arquivos do Explorador do Windows para a pasta selecionada. Com um arquivo selecionado ou sem seleção, o destino é a raiz do projeto. Arquivos existentes não são substituídos.
- No modo **Split**, o botão **Restaurar divisão padrão** agora fica no mesmo grupo de **Arquivos**, **Git** e **Split**.

## 0.15

### Desempenho
- Em Preferências → Geral, você pode ajustar o limite de quadros da interface sem reiniciar o Phoenix. O padrão é 60 FPS. A opção Automático segue o monitor e o modo de energia do sistema. O seletor destaca a opção ativa pela cor de fundo, sem contorno branco.
- Corrigido um problema que podia atrasar a exibição da saída e da digitação em uma sessão de terminal após trabalhar em segundo plano. Não é mais preciso arrastar uma seleção para atualizar a tela.
- O indicador de execução usa menos GPU e o terminal agrupa atualizações de tela durante saídas contínuas sem descartar texto.

### Git
- O diff do Git usa o visualizador de imagens integrado. Imagens modificadas aparecem lado a lado; para imagens novas ou excluídas, aparece apenas a versão disponível.
- Ao rolar até o fim de uma comparação, a última linha fica visível acima da barra de rolagem horizontal.

### Distribuição
- `make deploy-preview` prepara e confere o instalador sem publicar. `make deploy` publica no GitHub com o nome e a verificação de integridade exigidos pelo atualizador do Phoenix. Pré-releases não substituem a versão estável.

### Skills
- A nova skill `/phoenix-pipeline-deploy` cria o fluxo de prévia e publicação em outros apps sem mudar o formato das atualizações que as versões instaladas já aceitam.
- A nova skill `/phoenix-gpui-design`, de uso manual, aplica o estilo visual do Phoenix, Patch Builder e Geodata Editor a apps em Rust e GPUI. Ela orienta a manter as barras visíveis onde houver rolagem, mesmo com o ponteiro afastado.
- A nova skill `phoenix-readme` cria ou reescreve o README no estilo minimalista do Phoenix IDE. Só inclui uma captura de tela quando você a envia na chamada.

### Licença
- O Phoenix IDE agora está disponível sob a licença MIT.

### Editor
- A prévia Markdown exibe imagens PNG, SVG e outros formatos comuns, tanto em `![texto](caminho)` quanto em `<img>`. Caminhos relativos partem da pasta do documento e ficam dentro do projeto. A prévia também carrega imagens de endereços HTTP e HTTPS públicos, como os badges de um README.
- A prévia Markdown respeita `align="center"` em títulos e parágrafos, mantém os badges lado a lado enquanto houver espaço e preserva a nitidez das capturas de tela ao ajustar as imagens ao painel.

## 0.14

### Projetos e workspaces
- Ao abrir o Phoenix, as branches ficam recolhidas na barra lateral. Só o último projeto usado é expandido automaticamente, inclusive quando a pasta retomada é de uma worktree vinculada.

### Limites de uso
- O painel mostra o saldo do Codex sem casas decimais, como **6.639 créditos**. Se o limite de 5 horas acabar e ainda houver créditos, o rodapé mostra o saldo no lugar de 100%.

### Agentes
- Em **Preferências → Geral**, ative **Retomar sessões de agentes** para reabrir as conversas do último projeto ao iniciar o Phoenix. As dos demais projetos só são retomadas quando você os abre. A opção vem desligada.

### Terminal
- Abas e painéis do PowerShell fecham sem confirmação, mesmo com comandos em execução. Só sessões de agentes em execução pedem confirmação ao fechar.

## 0.13

### Git
- Na lista **Commits**, o ponto e a mensagem aparecem em azul para commits enviados e em violeta para commits ainda não enviados. Os não enviados também têm uma seta violeta.
- No modo **Split**, arraste a divisória entre **Arquivos** e **Git** para ajustar a altura dos painéis. **Restaurar divisão padrão** volta às duas metades iguais. O ajuste de altura não é salvo.
- O painel Git não reserva espaço em branco após avisos curtos. Durante um **Push** ou ao publicar uma branch, o botão fica desativado e só aparece mensagem se o envio falhar.
- A janela de resultado de **Merge local** oferece **Fazer push** para enviar a branch que recebeu o merge ao remoto que ela acompanha, sem trocar de branch ou worktree. **OK** continua fechando sem enviar.

## 0.12

### Terminal
- As abas de PowerShell e Oh My Pi voltam a mostrar o terminal assim que o programa produz saída, sem ficar em branco ao abrir ou reabrir uma sessão.

## 0.11

### Limites de uso
- Novo botão **Limites** no rodapé, ao lado de **Recursos**: mostra quanto do plano do Claude e do Codex já foi usado, pela janela mais apertada de cada um, com destaque a partir de 80% e de 95%. O painel **Limites de uso** detalha as janelas de 5 horas, semanal e semanal por modelo, com o percentual, quando cada uma renova e o plano da conta. Os números vêm dos provedores, com o login que o Claude Code e o Codex CLI já têm, e acompanham os chats abertos durante os turnos.
- O Phoenix consulta ao abrir, a cada 15 minutos com a janela ativa e ao voltar para ela; **Atualizar** respeita um intervalo mínimo por provedor e a pausa que o provedor pedir. Sem login, com login por chave de API ou sem o CLI instalado, o painel explica por que não há números.
- Os limites do Claude continuam aparecendo depois que o login do Claude Code vence: o Phoenix usa o login da Anthropic do Oh My Pi, que ele mantém em dia. Quem usa o Claude pelo Oh My Pi não precisa mais abrir o Claude Code para os números voltarem.
- Em **Preferências → Agentes → Limites de uso**, desligue a consulta de cada provedor; o Phoenix deixa de consultá-lo e apaga os dados guardados.
- O painel não mistura janelas de contas diferentes do Claude nem deixa uma consulta antiga apagar dados mais recentes do chat. Desligar um provedor cancela as consultas, preservando a pausa que ele pedir. Respostas inválidas não travam o painel.

### Projetos e workspaces
- **Excluir workspace** agora pergunta o que fazer com os projetos dele: **Mover para a raiz** os mantém na lista, fora do workspace, e **Remover projetos** os tira da lista junto com o workspace. Nada é apagado do disco; se houver terminais em execução ou arquivos não salvos nesses projetos, o Phoenix lista o que será perdido e pede confirmação antes de remover.
- No diálogo **Excluir workspace**, é possível escolher **Remover projetos** pelo teclado.
- **F3** agora fecha **Pesquisar projetos** quando a pesquisa já está aberta.

### Terminal
- As abas de terminal podem ser divididas em painéis, como no Orca: `Ctrl+\` abre um PowerShell à direita e `Ctrl+Shift+\` abaixo, também pelo botão direito na aba. Cada painel tem o próprio shell, um cabeçalho com os botões de dividir e fechar, e as divisões podem ser aninhadas e redimensionadas arrastando a faixa entre os painéis. As divisões não são restauradas ao reabrir o Phoenix.
- Quando o Phoenix era aberto pelo instalador (opção “Executar o Phoenix IDE” ao final da instalação ou da atualização), os terminais, agentes e limites de uso não encontravam programas instalados por junções do usuário, como o Codex CLI (`codex` não reconhecido, “Codex não encontrado”). O instalador não repassa mais essa restrição ao Phoenix.
- Os painéis mantêm espaço para os controles e o terminal ao redimensionar. O mouse opera no painel sob o ponteiro, o texto em composição fica na sessão de origem e as confirmações listam todos os painéis que serão encerrados. A aba só aparece como encerrada quando todos os painéis terminam. Reexecutar uma tarefa respeita o tamanho do painel **Executar**.

### Preferências
- A página de Preferências agora é dividida nas abas **Geral**, **Agentes**, **Terminal** e **Aparência**, em vez de uma lista longa. A última aba usada volta ao reabrir a página, e cada aba guarda a própria rolagem.
- O topo das Preferências deixou de mostrar o caminho completo do arquivo e ganhou **Abrir pasta**, que abre no Explorador a pasta onde o Phoenix guarda seus dados.
- A rolagem de cada aba é restaurada mesmo após fechar as Preferências. **Abrir pasta** funciona antes do primeiro salvamento, e o Phoenix só procura as versões instaladas do PowerShell ao visitar a aba **Terminal**.

### Interface
- A barra de título ganhou uma fênix dourada com contornos suaves e o cursor de terminal do ícone oficial do Phoenix.
- O campo de mensagem do Chat mantém a borda discreta ao receber foco, sem o contorno branco.
- O campo de mensagem do commit também mantém a borda discreta ao receber foco no painel Git.
- No Chat do Oh My Pi, o painel **Tarefas** some 60 segundos depois que todas as tarefas forem concluídas ou abandonadas. Tarefas em aberto e subagentes continuam visíveis.
- O Chat agora mostra **Aguardando o agente…** enquanto espera o primeiro sinal de resposta. Se o envio não for confirmado em 2 minutos, ou o cancelamento de um envio pendente não for respondido em até 10 segundos, a sessão é encerrada. O rascunho não confirmado pode ser recuperado em um novo Chat, sem reenvio automático.

## 0.10

### Projetos e workspaces
- Nova pesquisa de projetos, inspirada no Search Everywhere do IntelliJ: abra com **F3** (também com foco no terminal, no editor ou no navegador) ou com a lupa no cabeçalho, ao lado do navegador. Ela procura entre os projetos e worktrees da lista pelo nome, branch, workspace ou pasta, inclusive os ocultos pelo filtro de favoritos. As abas **Tudo**, **Projetos** e **Worktrees** alternam com Tab; ↑↓ navegam e Enter abre a pasta, expandindo o projeto e o workspace na lista.
- Ao remover todos os projetos, a pasta que ficava aberta (como a pasta do usuário) não aparece mais presa na lista. Pastas fora dos projetos só aparecem enquanto têm abas abertas, e o menu de contexto delas ganhou **Fechar pasta**.
- Sem projetos, os painéis **Arquivos** e **Git** não leem mais a pasta do usuário: mostram “Nenhum projeto aberto” até que um projeto seja adicionado.

### Git
- Ao abrir a comparação de um arquivo, a visualização rola até a primeira diferença e a deixa centralizada, com linhas de contexto acima, em vez de começar no topo do arquivo. Clicar de novo no arquivo volta à primeira diferença.
- Novo **Gerenciar branches…** no menu `⋯` do Git: lista as branches locais e as que só existem no remoto, com o último commit e etiquetas como “principal”, “aberta”, “worktree” e “não mesclada”. A lixeira exclui a branch local e, se marcado, também no remoto (GitHub), após uma confirmação que avisa quando a branch ou sua cópia remota têm commits fora da principal. A branch principal (inclusive de remotos que não se chamam `origin`), a aberta e as abertas em outra worktree ficam protegidas. Se a branch mudou desde a listagem, ou se a cópia remota avançou desde o último fetch, nada é apagado; uma tag de mesmo nome nunca é atingida.

### Interface
- O fundo escurecido das janelas de diálogo agora cobre também a barra de título. Arrastar a janela e os botões de minimizar, maximizar e fechar continuam funcionando com um diálogo aberto.

### Skills
- `phoenix-code-review` gasta menos tempo e tokens sem perder rigor: o coordenador mapeia o escopo uma vez e os revisores partem desse mapa, o número de revisores acompanha o tamanho da mudança (um só para commits e funcionalidades pequenas), cada um começa pelo diff e investiga com profundidade limitada, sem cortar o fluxo de uma funcionalidade até o armazenamento, e todos aplicam as quatro análises. Os revisores passam pistas ao dono de cada área por um registro compartilhado e, quando não podem gravar arquivos (como no Codex somente leitura), pela própria resposta; o coordenador recolhe as pistas pendentes e confere as linhas citadas antes de cada achado entrar na tabela. Só conta como consenso o achado que dois revisores sustentaram com evidência própria. O relatório continua na mesma tabela P0–P3.

## 0.9

### Projetos e workspaces
- Projetos que são subpastas do mesmo repositório Git não compartilham mais a linha `main`. Cada projeto mostra uma linha por worktree, que abre a própria subpasta dentro dela e só destaca esse projeto. Antes, clicar em `main` de um deles abria a pasta do repositório inteiro e marcava todos ao mesmo tempo. Uma worktree criada a partir desse projeto também abre na subpasta dele.
- Na lista de projetos, as linhas de branch e worktree ficam recuadas 12 px em relação ao nome do projeto, deixando claro a qual projeto pertencem.

## 0.8

### Arquivos
- Clicar em uma imagem na árvore abre a prévia na aba central, mantendo as proporções.
- Markdown e SVG abrem com o código à esquerda e a prévia à direita. É possível mostrar só o código ou só a prévia sem perder o rascunho; ao fechar e reabrir o arquivo, a aba volta ao modo dividido.
- O editor destaca a sintaxe de Markdown e SVG. No cabeçalho, os ícones de código, divisão e olho alternam entre os três modos, com espaço acima e abaixo do grupo.
- Na aba e no cabeçalho do visualizador, arquivos com alterações não salvas aparecem em negrito com `*` após o nome. Ao salvar, o nome volta ao normal, sem o texto “Salvo”.
- No editor, o botão **Salvar** tem a mesma altura dos botões de visualização (28 px) e cantos com raio de 4 px.
- A árvore de arquivos, as abas de documentos e a lista de alterações do Git usam ícones por nome e extensão. Pastas abertas e fechadas têm ícones distintos; arquivos desconhecidos mantêm um ícone genérico.
- As pastas de código-fonte (`src`) e desenvolvimento (`dev`) mantêm suas cores e não exibem mais o símbolo `</>`, tanto abertas quanto fechadas.
- Em **Preferências → Ícones de arquivos e pastas**, agora é possível voltar ao estilo clássico. Os ícones por tipo continuam sendo o padrão; a escolha é aplicada na hora e mantida ao reabrir o Phoenix.
- No cabeçalho de **Arquivos**, o ícone da pasta do projeto aparece sem a caixa de fundo, mantendo a cor e o alinhamento.
- `Ctrl+S` salva também no modo **Prévia**. Renomear um arquivo aberto atualiza o realce de sintaxe sem perder o rascunho, e a prévia Markdown reutiliza o texto enquanto ele não muda.
- Ao comparar versões recuperáveis de um SVG, a prévia acompanha a versão selecionada. A IDE limita o trabalho de converter e desenhar SVGs complexos.
- Textos que começam com uma assinatura de imagem, como `GIF89a`, continuam editáveis quando não têm extensão de imagem e o conteúdo não pode ser decodificado como imagem.
- Os ícones consideram a pasta pai, reconhecem maiúsculas e minúsculas também em extensões não ASCII e usam resolução adequada à escala da janela.

## 0.7

### Chat
- Saídas de ferramenta, diffs e mensagens de erro ou de diagnóstico do agente param em 256 KiB por item no chat, com um aviso de corte. Sessões longas com comandos verbosos ou arquivos grandes usam menos memória, e um agente que escreve muito no stderr não deixa mais a conversa lenta.
- Fechar uma aba de chat libera a memória das imagens coladas nela.

### Terminal
- Em Preferências → Histórico do terminal, escolha quantas linhas cada terminal guarda para rolar de volta: 1.000, 5.000, 10.000 (padrão) ou 20.000. A escolha vale também para os terminais já abertos; menos linhas usam menos memória e deixam o redimensionamento mais leve.

### Skills
- `phoenix-clean-repository` não chama mais um subagente para revisar a seleção e a documentação final. O próprio agente revisa o que descarta e o que preserva com as fontes abertas, e a limpeza termina mais rápido.

## 0.6

### Skills
- `phoenix-start-repository` agora cria o `.gitattributes` com `* text=auto eol=lf`, evitando diffs fantasmas no Git causados por diferenças de fim de linha (CRLF/LF).

### Interface
- Arquivos e pastas ignorados pelo Git, como `target` e `dist` quando estão no `.gitignore`, aparecem com nomes e ícones em cinza mais escuro na árvore sem deixar de ser navegáveis.
- O ícone do botão de execução (`F1`) fica verde só enquanto a tarefa roda; quando ela termina com sucesso, volta à cor normal sem precisar fechar a aba do terminal. Falhas continuam em vermelho.
- O topo do explorador mostra só o nome da pasta, alinhado ao ícone, sem o caminho completo embaixo.

## 0.5

### Interface
- As abas do projeto agora têm cantos com raio de 4 px, inclusive no foco pelo teclado.
- O Gerenciador de recursos mostra a CPU e a memória do navegador WebView2 separadas do Phoenix, sem contar os processos compartilhados mais de uma vez.

### Navegador de projeto
- A barra preserva o que você está digitando ao receber redirecionamentos e aceita o primeiro endereço durante a inicialização. Caminhos como `C:\Meu Projeto\README.md` não vão para o Google; buscas como `CI/CD para iniciantes` continuam funcionando.
- A aba permite tentar novamente após o encerramento inesperado do WebView2. Os atalhos de nova aba funcionam com foco na página, e a paleta de cores tem precedência sobre o navegador.
- Trocar de dispositivo, inclusive ao voltar ao Desktop, recarrega a página automaticamente com o novo perfil. O MacBook simula o layout horizontal sem rotação; a orientação informada pelo WebView2 e a detecção de toque podem depender do dispositivo Windows.
- **Selecionar elemento** preserva o alvo mesmo em páginas com URL longa, melhora nomes e HTML de controles e só confirma a cópia quando a área de transferência é atualizada.
- Ao colar várias linhas em um terminal sem colagem protegida, revise e confirme antes de enviá-las. Colar contexto de página no chat do Codex não seleciona skills por conta própria.

## 0.4

### Navegador de projeto
- Abra várias abas de navegador por projeto. Cada aba mantém sua página e seu histórico. A visualização usa o WebView2 do Windows, com modo Desktop ou emulação de iPhone, iPad e MacBook.
- A barra de endereço abre links e pesquisa texto no Google. Endereços sem protocolo, como `localhost:3000`, usam HTTP; um `https://` explícito é preservado.
- **Selecionar elemento** copia HTML, estilos e seletor. Cole no chat ou terminal de sua escolha; não é necessário ter um agente aberto.

### Interface
- O botão `+` abre o menu **Nova aba** para escolher PowerShell, um agente ou o navegador. `Ctrl+T` continua abrindo o PowerShell diretamente.

### Executar
- O indicador do `F1` gira apenas durante a preparação da tarefa. O botão volta a mostrar o ícone de execução verde quando a tarefa entra em execução ou termina com sucesso; em caso de falha, o ícone fica vermelho.

### Skills para agentes
- Cinco skills para configurar repositórios (`phoenix-start-repository`), planejar (`phoenix-create-plan`), implementar planos (`phoenix-implement-plan`), revisar código (`phoenix-code-review`) e limpar a pasta `.scratch` (`phoenix-clean-repository`).
- Instale com `npx skills add majestic-world/Phoenix` e atualize com `npx skills update`.
- A partir da versão 1.1.0, `phoenix-start-repository` inclui `@AGENTS.md` no `CLAUDE.md` para compartilhar as instruções com o Claude sem duplicá-las. Se o arquivo já existir, seu conteúdo é preservado.

### Extensões do Oh My Pi
- `phoenix-endpoint` adiciona o comando `/endpoint` para gerenciar provedores e modelos.
- `phoenix-turn-time` mostra a duração e o uso de tokens ao fim de cada turno.
- As duas extensões podem ser instaladas e atualizadas separadamente pelo marketplace Phoenix. Consulte as [instruções e a limitação conhecida no Windows](README.md#extensões-do-oh-my-pi).

## 0.3

### Projetos e workspaces
- Renomear projetos apenas no painel (a pasta no disco não muda).
- Workspaces para agrupar projetos: podem ser recolhidos, renomeados e excluídos; projetos se movem entre workspaces e a raiz pelo menu de contexto.
- Adicionar vários projetos de uma vez a partir das subpastas de uma pasta principal, com marcar todas e subpastas já adicionadas desativadas.
- Botão `+` no cabeçalho de cada workspace para adicionar um projeto direto nele.
- Projetos favoritos: estrela no menu de contexto e filtro no painel para listar só os favoritos.
- Nomes, workspaces e favoritos são mesclados quando várias instâncias salvam o perfil.

### Executar
- Botão de executar ao lado da casinha, com estados de iniciando, em execução e falha.
- Configurações de execução por projeto: Make, Cargo, npm, Gradle, Maven, Ant ou comando do PowerShell, com tarefas detectadas.
- `F1` executa a configuração ativa; se já estiver rodando, encerra a árvore de processos e executa de novo.
- Saída na aba Executar, aberta sem tirar o foco.

### Git
- Diff com faixa lateral que marca cada diferença por tipo e leva até ela ao clicar.
- Contagem de diferenças no cabeçalho com setas para anterior e próxima.
- Worktrees bloqueadas ou com a pasta apagada agora podem ser removidas.

### Atualizações
- Seção Atualizações nas Preferências com versão instalada, verificação manual e botão de atualizar.
- Consultas ao GitHub limitadas a uma a cada 10 segundos; falhas são exibidas.
- Canal de atualizações corrigido para `majestic-world/Phoenix`.

### Interface
- Diálogos com visual unificado (moldura, cabeçalho com ícone, campos, dicas, erros e rodapé).
- Botões do cabeçalho agrupados em uma barra; ícone de play substitui o de inseto.
- Barra lateral de projetos mais larga (302px em janelas largas, 270px abaixo de 1100px).
- Barras de rolagem sempre visíveis no explorador, listas do Git, Preferências, visualizador de arquivos, abas e chat.
