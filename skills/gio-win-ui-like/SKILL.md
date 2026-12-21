---
name: gio-win-ui-like
description: Cria e ajusta interfaces desktop em Go e Gio (gioui.org) com a aparência do WinUI 3 no Windows 11, em temas claro e escuro.
disable-model-invocation: true
metadata:
  version: "1.0.0"
---

# Gio com aparência de WinUI 3

Use por pedido explícito de `/gio-win-ui-like` ou `$gio-win-ui-like`. Implemente a interface funcional em Go e Gio. WinUI 3 é a referência visual e de interação, não uma troca de framework. Ao ajustar uma tela, preserve comandos, atalhos, dados e preferências do app.

## 1. Escolha uma janela de referência

Leia o `go.mod`, o tema e os widgets do projeto de destino. Identifique a tarefa principal e o que precisa permanecer visível durante a ação. **Abra a imagem local mais próxima antes de desenhar.** Se o usuário forneceu uma captura, ela tem prioridade. Use a Gallery como referência de controles; os demais apps mostram composições do Windows, não necessariamente a mesma tecnologia.

| Tarefa | Referência | O que reproduzir |
| --- | --- | --- |
| Navegar entre páginas | [WinUI 3 Gallery — ajustes](references/gallery-settings.png) | Barra de título com busca, navegação sobre a base, página contínua com canto superior esquerdo arredondado. Item atual com marcador vertical, inclusive sem hover. |
| Explorar um catálogo | [WinUI 3 Gallery — início](references/gallery-home.png) | Destaques horizontais acima de uma coleção que muda o número de colunas. Reserve a área ilustrada para conteúdo editorial real. |
| Ajustar preferências | [Configurações do Windows](references/windows-settings.png) | Caminho e título na mesma linha. Ícone, rótulo e descrição à esquerda; controle à direita. Separe expansão de ativação. |
| Conferir uma operação em lote | [PowerRename](references/power-rename.png) | Opções e ação principal na lateral; seleção, original e resultado alinhados em uma prévia flexível. |
| Inspecionar uma seleção | [Registry Preview](references/registry-preview.png) | Barra de comandos comum, documento de um lado, árvore e detalhes sincronizados do outro. |
| Editar um documento | [Bloco de Notas](references/notepad.png) | Título, menu curto, área de edição dominante e status discreto. |
| Trabalhar com abas e menus | [Explorador de Arquivos](references/explorer-menu.png) | Aba ativa conectada ao conteúdo, comandos abaixo dela e menu flutuante ancorado no ponto de interação. |
| Executar um comando rápido | [Advanced Paste](references/advanced-paste.png) | Campo em foco acima de uma lista curta, ícones alinhados e atalhos à direita. |
| Concentrar a tela em uma ação | Relógio [claro](references/clock-light.png) e [escuro](references/clock-dark.png) | Navegação compacta, valor dominante e ações agrupadas abaixo. Compare o contraste do mesmo comando nos dois temas. |

Use só as regiões que a tarefa exige. As imagens têm escalas diferentes: compare proporções e alinhamentos, não converta pixels da captura diretamente em medidas de layout. [Origem e licença das imagens](references/sources.md).

## 2. Construa a janela de fora para dentro

1. **Tema.** Aplique a [paleta por camada e estado](references/theme.md) num tema compartilhado do app, ao lado do `material.Theme`. Abra a prancha de controles do tema alvo: [claro](references/controls-light.png) ou [escuro](references/controls-dark.png). Use a preferência explícita do app ou, em modo automático, o valor `AppsUseLightTheme` do Registro do Windows. O Gio 0.10.3 não informa a aparência do sistema; releia o valor quando a janela voltar a ter foco (`app.ConfigEvent` com `Config.Focused`). Atualize também menus e diálogos ao trocar de tema.
2. **Base.** O Gio 0.10.3 não expõe Mica, Mica Alt nem janela transparente: pinte a base sólida que o tema define no lugar desses materiais. Não chame a DWM por conta própria esperando o efeito; o Gio pinta toda a área cliente e o material não apareceria. Deixe a base aparecer pelo título e pela navegação.
3. **Título.** Preserve a moldura nativa se não houver conteúdo integrado. Para título próprio, use `app.Decorated(false)`. Comece com 32 px de altura ou 48 px com busca. Marque apenas o espaço livre com `system.ActionInputOp(system.ActionMove)` dentro de um `clip.Rect`; reserve 46 px de largura por botão para minimizar, maximizar e fechar, acionados com `w.Perform(system.ActionMinimize)`, `ActionMaximize`/`ActionUnmaximize` e `ActionClose`. Alterne o glifo de maximizar/restaurar pelo `Config.Mode` de `app.ConfigEvent` e use vermelho com glifo branco no hover de fechar. No Windows, o Gio responde ao hit test apenas com bordas de redimensionamento e área de título; sem moldura nativa, o menu Snap Layouts sobre o botão de maximizar não aparece. Se ele for necessário, mantenha a moldura nativa.
4. **Corpo.** Use `layout.Flex{Axis: layout.Vertical}` na raiz, `layout.Rigid` nas barras fixas e `layout.Flexed(1, ...)` na área do conteúdo rolável. Zere `gtx.Constraints.Min` quando um filho não deve ser forçado a ocupar tudo. Com navegação lateral, coloque a página sobre a base com borda de 1 px no topo e à esquerda e raio de 8 px só no encontro dessas bordas (`clip.RRect` com `NW` apenas). Em uma página de ajustes, comece com 32–36 px de margem, 24–32 px entre grupos, 8 px entre título e grupo e 4 px entre linhas. Em um editor, entregue esse espaço ao documento.
5. **Escala.** Trabalhe em `unit.Dp` para layout e `unit.Sp` para texto; o Gio aplica DPI e escala de fonte via `gtx.Dp` e `gtx.Sp`. Use grade de 4 px e ajuste óptico de 1 px quando necessário. Ao estreitar, recolha a navegação, mova comandos secundários para o menu de excesso e empilhe controles sob rótulos longos antes que colidam. Preserve a ação principal.

## 3. Faça os controles parecerem e responderem como os do Windows

- **Tipografia:** no Windows, use a família Segoe UI Variable instalada no sistema, com Segoe UI como alternativa, por exemplo `th.Face = "Segoe UI Variable Text, Segoe UI"`. O shaper padrão do Gio carrega as fontes do sistema; confira na janela qual família e qual peso semibold foram de fato resolvidos e, se a variável falhar, fique com Segoe UI. Comece com tamanho/entrelinha de 14/20 para corpo e comandos, 12/16 para legenda e metadados, 14/20 semibold para seções, 20/28 semibold para subtítulos e 28/36 semibold para título de página, aplicando `LineHeight` no `LabelStyle`. Os atalhos `material.H1`…`Caption` seguem a escala do Material, não a do Windows; use `material.Label(th, size, txt)`. Reserve monoespaçada para conteúdo técnico. Respeite a escala de texto e deixe a altura crescer com ela.
- **Ícones:** use a fonte Segoe Fluent Icons quando disponível, desenhando o codepoint num rótulo com essa família. O Gio não renderiza SVG: para glifos Fluent em SVG, converta-os para `clip.Path` ou IconVG (`widget.NewIcon`). Centralize glifos de 16 px em comandos e de 20 px em linhas de ajustes. Use a cor do texto, com nome acessível (`semantic.LabelOp`) e dica para botões sem rótulo. Preserve o cursor padrão em botões, `pointer.CursorPointer` em links e `pointer.CursorText` na edição.
- **Componentes:** consulte as [medidas e interações por controle](references/controls.md) para cada família que a tela usa. Os widgets de `widget/material` seguem o Material Design: estilize-os ou componha os controles do app sobre `widget.Clickable`, `widget.Editor`, `widget.Bool`, `widget.Enum`, `widget.Float` e `widget.List`. Preserve edição, seleção de texto, IME, navegação por teclado e semântica acessível.
- **Estado:** mantenha foco, seleção, expansão e rolagem em structs que sobrevivem entre quadros, com tags e IDs estáveis por item. Compartilhe ações entre menu, botão e atalho. **Todo campo de texto perde o foco ao clicar fora dele:** o Gio só troca o foco por `key.FocusCmd`, e clicar numa área vazia ou num botão mantém o foco no `widget.Editor`. Registre na raiz da janela, envolvendo todo o conteúdo, um handler de `pointer.Press` e trate os eventos dele antes de desenhar os widgets, executando `gtx.Execute(key.FocusCmd{})`; o campo clicado no mesmo quadro retoma o foco no próprio `Update`. Faça Enter (`widget.SubmitEvent`) e Escape encerrarem a edição do mesmo modo. Sem isso o marcador de foco e o cursor ficam presos até outro campo ser clicado. Separe selecionado, hover, pressionado, foco por teclado e indisponível. Faça transições curtas apenas no elemento que mudou, pedindo novos quadros com `gtx.Execute(op.InvalidateCmd{At: ...})` só enquanto durarem; com movimento reduzido, mostre o estado final diretamente.

## 4. Compare com a referência

Execute as verificações do projeto (`go vet`, `go test` e o build do app) e abra o app real. Capture a mesma tarefa na largura normal e na mínima suportada. Compare primeiro a divisão da janela, depois linhas de base, altura dos controles, cantos, bordas e contraste. Corrija diferenças no componente ou token compartilhado, não com deslocamentos por instância.

- Nos temas suportados, confira a janela ativa e inativa, conteúdo vazio e preenchido, rótulos longos e escala de 100% e 150% quando disponível. Em alto contraste, compare a separação dos controles com a [Calculadora](references/calculator-contrast.png).
- Clique em cada campo de texto e depois numa área vazia, num texto e num botão sem relação: o marcador de foco e o cursor de inserção devem sumir. Clique de um campo direto em outro: só o segundo fica focado.
- Execute a ação principal com mouse e teclado. Confirme foco visível, seleção persistente ao sair com o ponteiro, controles indisponíveis inertes, retorno do foco ao fechar camadas e acesso ao último item rolável.
- Se alterou o título, teste arraste, duplo clique, maximizar/restaurar, redimensionamento pelas bordas e fechamento com a confirmação do app. Verifique que clicar na busca ou nas abas não arrasta a janela.

Informe a referência usada, o que observou na janela e o que ficou sem verificação. Diferencie efeitos nativos de aproximações em Gio, como a base sólida no lugar de Mica.
