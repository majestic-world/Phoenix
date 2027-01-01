# Phoenix IDE

IDE para organizar projetos e trabalhar com terminais, agentes e Git.

## Linguagem

### Organização

**Workspace**:
Grupo nomeado de **Projetos** na barra lateral. Um projeto também pode ficar fora de qualquer workspace.

**Projeto**:
Pasta cadastrada no Phoenix. Pode ser uma pasta sem Git, a raiz de um repositório ou uma subpasta dele.

**Worktree**:
Cópia de trabalho Git de um **Projeto**, principal ou adicional. Se o projeto foi cadastrado por uma subpasta, a pasta de trabalho do projeto é a subpasta correspondente em cada worktree.

### Abas e terminal

**Aba**:
Item da barra central associado a uma pasta de trabalho. Pode conter um terminal, um chat, um navegador, um arquivo ou uma comparação Git.

**Painel de terminal**:
Área de uma **Aba** de terminal dedicada a uma **Sessão de terminal**. Uma aba de terminal pode ter vários painéis independentes.

**Sessão de terminal**:
Instância de um shell, de um **Agente** ou de um comando executado no terminal, com seu próprio histórico de saída. É exibida em um **Painel de terminal**.

### Execução

**Tarefa**:
Comando que os arquivos de build da pasta aberta oferecem, como um alvo do Make ou um script do npm. Aparece no painel **Tarefas**.

**Configuração de execução**:
**Tarefa** ou comando do PowerShell salvo com um nome em um **Projeto**.

### Agentes e chat

**Agente**:
Ferramenta que recebe pedidos e trabalha no contexto da pasta aberta, como Codex ou Claude Code. Pode ser usada no chat nativo ou no terminal.

**Sessão de chat**:
Conversa com um **Agente** no chat nativo do Phoenix, em uma **Aba** própria.

**Turno**:
Ciclo de trabalho de um **Agente** em resposta a uma mensagem em uma **Sessão de chat**, até o processamento terminar ou ser interrompido.
