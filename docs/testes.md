# Verificação no Windows

Os cenários em `tests/*.mjs` recebem o adaptador de automação de janela `computer` do omp. `verifyPowerShell` usa um arquivo sentinela para conferir o diretório inicial. `verifyIndex` lança o Phoenix com preferências isoladas, interage com o painel e confere o índice com Git. `measureInteraction` prepara uma worktree temporária, quatro terminais e um diff de 20 mil linhas. Execute os cenários de janela separadamente, a partir da raiz, sem outra janela do mesmo executável. Passe uma cópia do executável (e da pasta `conpty` ao lado dele) fora do checkout: dentro dele, a build usa um perfil próprio e ignora as preferências do cenário. Os cenários tomam o teclado e o mouse em alguns passos; não use o computador enquanto rodam. Os cenários de medição usam a disposição de referência a 100% de escala e exigem a janela descoberta.
`verifyMerge` abre o projeto por uma subpasta, com o ambiente inicial apontando para outro repositório, e verifica o cancelamento pelo teclado, a invalidação do destino e quais referências o merge realmente alterou.

`verifyAgentResume` usa quatro projetos temporários e agentes locais de teste para conferir a retomada sob demanda após reinícios, a preservação dos modos Terminal e Chat e a desativação da preferência.

`verifyChat` usa um agente ACP de teste local, sem rede ou credenciais, para verificar os dois modos de abertura, a mudança de configuração, uma rajada de 1.000 fragmentos, a recusa de uma permissão e o cancelamento de um turno.
`verifyChatPermission` usa um Claude simulado localmente para verificar quatro etapas de raciocínio, as prévias de `Write` e `Edit` antes de os últimos fragmentos chegarem e a recusa de um pedido que oferece aprovação por sessão.

## Phoenix Web

Priorize fluxos completos pelo navegador conectado ao Phoenix real, conferindo os efeitos no desktop. Use executável real, perfil isolado, projetos e worktrees temporários e agentes locais de teste; avalie o resultado observável, não nomes de componentes ou chamadas internas. Testes diretos de API ficam para falhas, permissões, reconexão e limites difíceis de provocar pela interface, sem manter uma suíte paralela de todo o contrato HTTP e WebSocket.

Com um Chromium descartável em 1280 × 800 e o Phoenix compilado, chame `verifyPhoenixWeb(computer, tab, 'target/release/phoenix.exe')` de `tests/phoenix-web-window.mjs`. O cenário usa uma cópia do executável, um perfil temporário, um agente ACP local e nenhum Tailscale. Confere bloqueio de acesso sem autorização e de outra origem, código nas duas telas, recusa de permissão, reconexão sem repetir o prompt, arquivo salvo, revogação e parada. Também cobre remoção de projeto com recuperação do rascunho, recusa do envio inicial, reserva cancelada por interrupção, atenção, sugestões de comandos e arquivos, digitação direta no terminal, grade móvel, histórico do terminal, junção fora do projeto e Git com worktree inteira. Use o mesmo cenário com a build de depuração no checkout.

Em uma rede de teste, abra a URL HTTPS na PWA instalada no Chrome para Android e no Safari para iOS. Confira o teclado, rotação, bloqueio, retorno à sessão sem reenvio e troca de rede. Pare uma das duas instâncias e confira se a outra continua publicada. Compare memória privada, CPU e tráfego com o recurso desligado, ligado sem cliente, transmitindo e após fechar a última página. Separe os processos da IDE, do agente e do Tailscale.

O cenário define `PHOENIX_WEB_LOCAL_ONLY=1` no processo descartável para impedir a publicação, inclusive em máquinas com Tailscale instalado. Para testar a CLI ausente ou desconectada, use um ambiente separado sem essa variável.

A implementação local está coberta pelo cenário acima, mas o aceite integrado permanece aberto. Verificações pendentes:

- **Portas:** o Windows desta máquina reserva a porta 3000 (`EACCES`); o cenário exercitou 3001 a 3003. Falta exercitar a 3000 livre e o esgotamento, inclusive um erro geral de abertura limitado.
- **Tailscale e publicação:** uma tailnet real com Serve e HTTPS autorizados pelo administrador ainda precisa validar a URL privada efetiva, o QR Code, a CLI ausente ou desconectada, o consentimento HTTPS pendente, o conflito com outro Serve, duas instâncias, a perda do processo, o encerramento normal e inesperado, a ausência de exposição na LAN ou por Funnel, a preservação de outros serviços e a reabertura da PWA quando só a porta local muda.
- **Autorização:** completar com pedido expirado, revogação com ação pendente, dois dispositivos autorizados mantendo o outro funcionando e confirmação de que dados privados não aparecem no cache, na URL ou nos logs.
- **Sessões, terminal e chat:** validar duas worktrees, painéis divididos, troca de processo em um painel, foco do desktop minimizado, rejeição de identificadores antigos, cliente lento e consulta de sessões em segundo plano sem retomá-las. Cobrir a criação de aba com inicialização lenta, programa ausente, login interativo e perda de conexão depois de criar. O chat automatizado usa um agente ACP local; falta repetir nos adaptadores Codex, Claude Code e OpenCode e na disputa por uma pergunta entre desktop e celular.
- **Arquivos e Git:** falta a matriz integrada com duas worktrees, links, junctions, limites de imagem e de diff, arquivo removido, rascunho local, pasta sem repositório, ausência de projeto e troca de contexto durante uma leitura lenta.
- **PWA e instalação:** instalar e abrir em Android e iOS físicos, testar pareamento no contexto instalado, teclado virtual, rotação, bloqueio, segundo plano, perda de rede, troca entre Wi-Fi e rede móvel, atualização do Phoenix e retorno à última sessão; validar também tablet e navegador desktop. Emulação de tamanho no Windows não substitui Safari em iOS real. Uma cópia da build release fora do checkout foi usada sem Node no `PATH` do Phoenix, mas ainda falta instalar o pacote em outra máquina.
- **Desempenho:** comparar na mesma máquina e carga o recurso desligado, ocioso, conectado sem painel, chat em transmissão, terminal intenso, dois clientes no mesmo alvo, cliente lento e retorno ao repouso; medir CPU, memória privada, tráfego, operações Git e tempo de liberação, separando o Tailscale e os processos dos agentes. Amostras pontuais de memória privada do processo release antes e depois de ativar sem cliente oscilaram entre −0,6 e +1,2 MiB; não estabelecem limite nem comparam com uma build de referência, e CPU e banda em carga não foram medidas.
- **Metas propostas, ainda não medidas:** até 1 MiB de memória privada adicional com o recurso desligado e 10 MiB em repouso ligado, contra uma build de referência equivalente; até 5 s para liberar recursos após desconexão detectada; até 60 s para detectar uma conexão abandonada; até 30 atualizações visuais por segundo no terminal remoto sob saída contínua; sem clientes, zero operações Git, serializações de grade e transmissões de conteúdo adicionais atribuíveis ao Phoenix Web.

## Terminal e Git

Para validar uma CLI real, use a janela do Phoenix: abra um menu, digite acentos, cole várias linhas, redimensione e confira `Shift+Tab`. Consultar a versão da CLI não testa a entrada interativa no ConPTY. Não é preciso enviar um pedido ao modelo.

No Windows 10 e no Windows 11, valide com o instalador de distribuição: em uma aba PowerShell, digite `echo OKx`, apague o `x` com Backspace e pressione Enter; a saída deve ser `OK`. Confira as setas e abra o Oh My Pi para testar `Shift+Tab` sem enviar um pedido ao modelo. O teste de integração abaixo prepara a mesma versão do console do instalador e verifica as teclas lidas pelo PowerShell; no Windows 11, também passa pelo console do sistema:

```powershell
node scripts/conpty.mjs target/test-conpty
$env:PHOENIX_TEST_CONPTY_DIR = (Resolve-Path target/test-conpty).Path
cargo test --locked conpty_keyboard_records_reach_powershell_with_modifiers -- --ignored
```

Para conferir o isolamento, altere o mesmo caminho em duas worktrees descartáveis. Prepare uma versão em uma delas, edite o arquivo de novo e faça o commit pela janela. Confira com `git show HEAD:<caminho>` e `git status` em ambas: só a versão preparada deve entrar no commit, a edição posterior deve permanecer no disco e a outra worktree deve manter seu índice e `HEAD`. Repita a troca de contexto enquanto um diff grande carrega: a resposta atrasada não deve aparecer na outra pasta.

## Limites de uso

Use respostas locais e relógio controlado para testar o agendamento. Ao comparar a consulta avulsa com os eventos do chat, confira estes casos:

- No Codex, `primary` e `secondary` indicam posições, não durações. Um plano só semanal pode trazer `10080` em `windowDurationMins` de `primary`. Uma atualização recente do chat adia a consulta automática.
- No Claude, `utilization` de `0.82` no evento do chat equivale a `82` na resposta HTTP. A renovação vem em segundos Unix no evento e em data ISO 8601 na consulta. Nem toda chave `seven_day_*` representa um modelo.
- Um evento parcial preserva as janelas e renovações omitidas. Se chegar durante a consulta, os campos mais recentes prevalecem. Não misture leituras do Oh My Pi com eventos do Claude Code: podem ser de contas diferentes.
- Ao desligar e religar um provedor, uma resposta antiga não deve restaurar dados. A pausa por HTTP 429 continua valendo mesmo assim: teste `Retry-After` em segundos, como data HTTP e, na ausência de valor válido, a espera de 15 minutos do Claude.

## Navegador e instalador

`verifyBrowserPanel` abre uma aba em perfil temporário e verifica o encerramento do WebView2 ao fechá-la. Passe `verifyNavigation`, `verifyDelivery`, `verifyLongPage`, `verifyCancellation` ou `verifyDevices` como `scenario` para testar histórico, cópia seguida de colagem manual, truncamento, cancelamento ou emulação. A opção `missingRuntime: true` muda o caminho do runtime somente para o processo de teste; não remova o Evergreen da máquina de desenvolvimento.

A criação do controlador WebView2 é assíncrona. Processar mensagens do Windows dentro do clique pode fazer o GPUI entrar de novo na atualização em curso. Ao fechar a aba durante a abertura, confira que uma resposta tardia não recria o navegador. Na seleção, trate o conteúdo da página como dados não confiáveis: a coleta usa um contexto isolado, sem ponte de comandos para a IDE. Navegar ou trocar de aba deve invalidar a captura em andamento.

Com o Evergreen disponível, use `verifyBrowserPanel` com `installed: true` e `scenario: verifyDelivery` para testar diretamente o executável instalado. Confira que selecionar **Salvar** não envia o formulário, que só **Enviar** entrega o texto colado ao agente local e que a mensagem não contém valores de formulário nem parâmetros da URL.

**Verificações pendentes:**

- Em Windows descartável sem Evergreen, execute o instalador original em cenários separados: aceite a instalação do runtime, recuse-a e aceite sem conexão. Se o runtime continuar ausente, confira que chat, terminal e editor funcionam. Instale o Evergreen depois e repita o teste de entrega sem reinstalar o Phoenix. `missingRuntime: true` não testa o instalador.
- Em dois monitores com escalas diferentes, mova a janela entre as telas e confira se o destaque e o clique continuam no mesmo elemento. Essa verificação foi adiada e não bloqueia as demais.

## Desempenho

Para medir abertura a quente sem agentes, forneça uma pasta de trabalho e um diretório temporário de preferências vazio:

```powershell
$profileDir = Join-Path $env:TEMP ([guid]::NewGuid())
New-Item -ItemType Directory $profileDir | Out-Null
.\tests\window-timing.ps1 -Executable (Resolve-Path .\target\release\phoenix.exe) -Directory $PWD -ProfileRoot $profileDir -Samples 20
```

O cronômetro para quando a janela apresenta a resposta ao clique, não quando o comando de entrada retorna. As medições de interação usam uma célula de terminal colorida como confirmação visível da tecla e da troca de aba.

Metas de referência para a build de distribuição, não resultados da versão atual:

| Medição | Meta |
| --- | --- |
| Início do processo até a resposta visível ao clique, com cache aquecido | p95 ≤ 1 s |
| Tecla até o eco local sob carga | p95 ≤ 50 ms |
| Troca de aba até a sessão correta aparecer sob carga | p95 ≤ 100 ms |
| Memória privada da IDE em repouso, uma janela sem shells nem agentes | ≤ 150 MiB |

Compare na mesma máquina e registre versão do Windows, build, CPU, GPU, RAM, armazenamento e frequência da tela. Em `measureInteraction`, mantenha o diff aberto e os três terminais em segundo plano emitindo 120 caracteres e um contador a cada 50 ms. Separe os bytes privados do Phoenix do total da árvore de processos para não atribuir à IDE o custo dos shells.
