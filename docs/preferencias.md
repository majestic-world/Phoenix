# Preferências

- **Preferências** (ou `Ctrl+,`) abre uma janela sobre o projeto, com as abas **Geral**, **Aparência**, **Agentes**, **Skills**, **Terminal** e **Acesso remoto** à esquerda. Ela volta à última aba usada enquanto o Phoenix estiver aberto, e cada aba guarda a própria rolagem. Feche com `Esc`, `Ctrl+,`, o **X** ou um clique fora.
  **Procurar**, no topo da janela, mostra as opções de todas as abas que combinam com o texto, sem diferenciar acentos nem maiúsculas. `Esc` limpa a busca antes de fechar. Em janelas muito estreitas, as abas mostram só os ícones.
- **Geral**
  - **Interface dos agentes**: **Terminal** é o padrão. **Chat** abre novas sessões do Codex, Claude Code, Oh My Pi e OpenCode com uma conversa nativa na pasta do projeto. A escolha é global, não converte abas abertas nem afeta o PowerShell.
  - **Retomar sessões de agentes** vem desligado. Ao sair normalmente, o Phoenix lembra os agentes em execução e o modo de cada aba. Na próxima abertura, retoma apenas os do último projeto selecionado. Os outros aguardam até você abrir a pasta ou worktree, mesmo que reinicie a IDE mais uma vez. Desligar a opção limpa as retomadas pendentes sem encerrar as abas abertas.
    O histórico fica com cada agente. A retomada recupera a conversa, não o processo interrompido, os rascunhos não enviados ou os painéis do PowerShell. No terminal, o Codex usa a última conversa da pasta (`resume --last`), então várias abas dele na mesma pasta podem voltar à mesma conversa. Agentes abertos antes de ativar a opção também podem usar a última conversa disponível.
  - **Atualizações**: a versão instalada e **Verificar agora**. Veja [Atualizações](atualizacoes.md).
  - **Worktrees**: a pasta das novas worktrees (`%USERPROFILE%\phoenix` por padrão).
- **Agentes**
  - **Créditos do Codex**: consulte o saldo em **Limites de uso**. Quando a janela de 5 horas se esgota e há créditos disponíveis, o rodapé mostra o saldo em vez de 100%. O painel mantém os percentuais e os horários de renovação.
  - **Agentes e ferramentas**: cada linha reúne o ícone, o caminho do executável e, para os agentes, a opção **Acesso completo**. Use a pasta para escolher um executável e **Usar PATH** para voltar à busca automática. Para PowerShell, **Automático** volta a respeitar a família escolhida.
    O acesso completo vem desligado e vale para novas sessões do agente em todos os projetos. No OpenCode, aplica-se apenas ao terminal. Quando ativado, o agente pode executar comandos e acessar arquivos e rede com as permissões da sua conta. Trocar o acesso pelo chat abre uma nova conversa; para revogá-lo em um processo já aberto, encerre a aba.
  - **Limites de uso**: **Consultar limites do Claude** e **Consultar limites do Codex** vêm ligadas. O Codex CLI usa o login do ChatGPT. Para consultar `api.anthropic.com`, o Phoenix prefere o login do Claude Code. Se estiver ausente ou vencido, lê o login válido mais recente da Anthropic no Oh My Pi, sem alterar o banco de dados. O plano do Claude Code só é reaproveitado se as duas contas tiverem o mesmo identificador.
    Desligar um provedor remove o indicador e os dados dele, interrompe as consultas e ignora atualizações do chat. Religar não cancela uma pausa exigida pelo provedor. Com os dois desligados, o botão **Limites** some do rodapé.
- **Skills**
  - Lista as [skills do Phoenix](../skills/) em três grupos: **Precisam de atenção** (com atualização, incompletas, fora do catálogo ou de outra origem), **Instaladas** e **Disponíveis**. Clique em uma skill para ler a descrição inteira; a lixeira remove. O Phoenix consulta o GitHub ao abrir a aba, no máximo a cada 5 minutos; **Verificar agora** repete a consulta. Sem conexão, aparecem só as instaladas.
  - **Instalar**, **Atualizar** e **Remover** usam a CLI `skills` pelo `npx` e exigem o Node.js. A instalação é global: os arquivos ficam em `%USERPROFILE%\.agents\skills`, lida por Codex, OpenCode e Oh My Pi, com uma ligação em `%USERPROFILE%\.claude\skills` para o Claude Code. As skills instaladas antes com `npx skills add -g` aparecem na lista, e as instaladas pelo Phoenix podem ser gerenciadas pela CLI.
  - **Falta no Claude Code** ou **Só no Claude Code** indicam uma instalação incompleta; **Completar** corrige. **De outra origem** indica uma skill com o mesmo nome que não veio do Phoenix: **Substituir** troca os arquivos dela, com confirmação. **Fora do catálogo** indica uma skill que o Phoenix deixou de publicar.
  - Atualizar substitui os arquivos da skill, inclusive alterações feitas neles. Sessões de agentes abertas podem precisar ser reiniciadas.
- **Terminal**
  - **PowerShell**: ao abrir esta aba, o Phoenix procura o PowerShell 7 e o Windows PowerShell 5.1 e mostra a versão e o caminho de cada um. A escolha é pela família e o executável é procurado a cada nova aba de terminal, então atualizar de 7.5 para 7.6 não exige nada. Sem o 7 instalado, um alerta oferece o download e o comando `winget`; sem escolha, o Phoenix usa o 7 quando existe. Se a família escolhida sumir, a aba abre com a outra e avisa.
  - **Histórico do terminal**: quantas linhas cada terminal guarda para rolar de volta: 1.000, 5.000, 10.000 (padrão) ou 20.000.
- **Aparência**
  - **Tema**: escolha entre seis paletas para a janela, os painéis e o terminal. **Grafite** é o padrão.
  - **Ícones de arquivos e pastas**: **Por tipo** (padrão) ou **Clássico**. Veja [Arquivos e Git](arquivos-e-git.md).
  - **Cor primária**: escolha uma amostra, ajuste a cor ou digite um hexadecimal e clique em **Aplicar cor**. A escolha vale para todos os temas e fica salva ao reabrir. **Restaurar original** recupera o destaque do tema atual (roxo no Phoenix Escuro e no Phoenix Claro).
    Em **Texto dos botões primários**, escolha uma cor e clique em **Aplicar ao texto**. Isso muda apenas o texto e os ícones desses botões. **Usar automático** recupera o contraste padrão sem mudar a cor de fundo.
  - **Fonte do app**: **Inter** (padrão) e **JetBrains Mono** acompanham o Phoenix. Também é possível escolher uma família instalada no sistema. A escolha vale para a interface e o código, inclusive em arquivos já abertos; só o terminal mantém a fonte fixa para preservar a grade.

  As preferências ficam em `%LOCALAPPDATA%\Phoenix IDE\projects.json`. Uma build executada de dentro do checkout que a compilou (`make run`, `make dev`) usa um perfil próprio em `%LOCALAPPDATA%\Phoenix IDE\builds\<checkout>-<pasta da build>-<hash>\projects.json`, então seus projetos não se misturam com os do Phoenix instalado nem com os de outras builds; **Abrir pasta**, no fim da lista de abas das Preferências, abre no Explorador a pasta do perfil em uso. Várias instâncias podem usar o mesmo perfil ao mesmo tempo: cada uma salva só o que mudou, sem desfazer as mudanças das outras, e uma permissão de acesso total revogada em uma instância não é restaurada por outra. Reabrir o Phoenix não relança processos.

## Erro crítico

Se um erro interno fechar o Phoenix, a tela **Erro crítico** mostra a mensagem, o local no código e a pilha de chamadas. O relatório fica na pasta `crashes` do perfil, ao lado de `projects.json`. Revise-o antes de compartilhar: ele pode conter caminhos do seu computador.

Os nomes das funções na pilha vêm do `phoenix.pdb`, que o instalador coloca ao lado do executável. Se você copiar só o `phoenix.exe`, a pilha mostra apenas endereços. Falhas fora do Rust, como um acesso inválido à memória em um driver, não abrem essa tela; procure-as no Visualizador de Eventos do Windows.

## Phoenix Web

Em **Preferências → Acesso remoto**, selecione **Ativar Phoenix Web**. O recurso vem desligado. O endereço local usa 127.0.0.1 e a primeira porta disponível a partir de 3000. É possível usá-lo sem Tailscale. Para ativar também nas próximas aberturas, marque **Iniciar automaticamente com o Phoenix**. Desativar o servidor não desmarca essa opção.

1. Para acessar por outro dispositivo, conecte ambos à mesma rede Tailscale. O Phoenix inicia o Serve privado. Se a rede exigir MagicDNS, HTTPS ou autorização do administrador, confira a solicitação e use **Tentar novamente**. Certificados HTTPS podem registrar o nome DNS do computador nos registros públicos de transparência. Não habilite Funnel.
2. Abra a URL HTTPS indicada ou leia o QR Code. Se a porta externa ou o nome da máquina mudar, use o novo endereço e instale novamente se necessário. Para instalar no Android, use **Instalar aplicativo** no Chrome; no iOS, abra no Safari e use **Compartilhar → Adicionar à Tela de Início**.
3. Dê um nome ao dispositivo e selecione **Solicitar acesso**. Confira o código nas duas telas e autorize somente o pedido que você iniciou. O navegador e a versão instalada podem precisar de autorizações distintas. **O terminal executa comandos com as permissões da sua conta do Windows.** Use **Revogar** para remover um dispositivo.
4. Escolha o projeto, a worktree e a sessão. A leitura de arquivos usa a versão salva; o Git abrange a worktree inteira. Para outra tarefa, use **Nova sessão**. Em um terminal, confirme o envio depois de verificar qual programa está pronto. No chat, **Enviar após este turno** reserva uma mensagem, sem interromper o agente.

Mantenha o computador ligado e a IDE aberta. A desconexão não encerra as abas. Confira o histórico antes de repetir qualquer envio sem confirmação. Desativar o recurso ou sair do Phoenix encerra a publicação daquela instância.
