# Verificação no Windows

Os cenários em `tests/*.mjs` recebem o adaptador de automação de janela `computer` do omp. `verifyPowerShell` usa um arquivo sentinela para conferir o diretório inicial. `verifyIndex` lança o Phoenix com preferências isoladas, interage com o painel e confere o índice com Git. `measureInteraction` prepara uma worktree temporária, quatro terminais e um diff de 20 mil linhas. Execute os cenários de janela separadamente, a partir da raiz, sem outra janela do mesmo executável. Os cenários de medição usam a disposição de referência a 100% de escala e exigem a janela descoberta.
`verifyMerge` abre o projeto por uma subpasta, com o ambiente inicial apontando para outro repositório, e verifica o cancelamento pelo teclado, a invalidação do destino e quais referências o merge realmente alterou.

`verifyAgentResume` usa quatro projetos temporários e agentes locais de teste para conferir a retomada sob demanda após reinícios, a preservação dos modos Terminal e Chat e a desativação da preferência.

`verifyChat` usa um agente ACP de teste local, sem rede ou credenciais, para verificar os dois modos de abertura, a mudança de configuração, uma rajada de 1.000 fragmentos, a recusa de uma permissão e o cancelamento de um turno.
`verifyChatPermission` usa um Claude simulado localmente para verificar quatro etapas de raciocínio, as prévias de `Write` e `Edit` antes de os últimos fragmentos chegarem e a recusa de um pedido que oferece aprovação por sessão.

## Phoenix Web

Com um Chromium descartável em 1280 × 800 e o Phoenix compilado, chame `verifyPhoenixWeb(computer, tab, 'target/release/phoenix.exe')` de `tests/phoenix-web-window.mjs`. O cenário usa uma cópia do executável, um perfil temporário, um agente ACP local e nenhum Tailscale. Confere bloqueio de acesso sem autorização e de outra origem, código nas duas telas, recusa de permissão, reconexão sem repetir o prompt, arquivo salvo, revogação e parada. Use o mesmo cenário com a build de depuração no checkout.

Em uma rede de teste, abra a URL HTTPS na PWA instalada no Chrome para Android e no Safari para iOS. Confira o teclado, rotação, bloqueio, retorno à sessão sem reenvio e troca de rede. Pare uma das duas instâncias e confira se a outra continua publicada. Compare memória privada, CPU e tráfego com o recurso desligado, ligado sem cliente, transmitindo e após fechar a última página. Separe os processos da IDE, do agente e do Tailscale.

O cenário define `PHOENIX_WEB_LOCAL_ONLY=1` no processo descartável para impedir a publicação, inclusive em máquinas com Tailscale instalado. Para testar a CLI ausente ou desconectada, use um ambiente separado sem essa variável.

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
