# WinUI em Gio

APIs e limites de Go e Gio para o visual descrito na [skill](../SKILL.md), no [tema](theme.md) e nos [controles](controls.md). Os limites citados são os do Gio 0.10.3; em outra versão, confira se continuam valendo. Nas verificações do projeto, execute `go vet`, `go test` e o build do app.

## Janela

- **Tema:** crie os papéis num struct de tema do app, ao lado do `material.Theme`, com valores `color.NRGBA` (alfa não pré-multiplicado, o que `paint.ColorOp` e `paint.Fill` esperam). Complete os valores de 6 dígitos da tabela com `FF`.

  ```go
  func rgba(v uint32) color.NRGBA {
  	return color.NRGBA{R: uint8(v >> 24), G: uint8(v >> 16), B: uint8(v >> 8), A: uint8(v)}
  }

  var darkBase = rgba(0x202020FF)
  var darkControl = rgba(0xFFFFFF0F)
  ```

  Passe também `Fg`, `Bg`, `ContrastBg` e `ContrastFg` do `material.Theme` a partir desses papéis, para que os widgets de `material` que o app ainda use acompanhem o tema. O Gio não informa a aparência do sistema: em modo automático, leia `AppsUseLightTheme` no Registro do Windows e releia quando a janela voltar a ter foco (`app.ConfigEvent` com `Config.Focused`).
- **Base:** o Gio não expõe Mica, Mica Alt, Acrylic nem janela transparente. Pinte a base sólida e o fundo sólido do menu. Não chame a DWM por conta própria esperando o efeito: o Gio pinta toda a área cliente e o material não apareceria.
- **Título:** para título próprio, use `app.Decorated(false)`. Marque o arraste com `system.ActionInputOp(system.ActionMove)` dentro de um `clip.Rect`. Acione os botões com `w.Perform(system.ActionMinimize)`, `ActionMaximize`/`ActionUnmaximize` e `ActionClose`, e alterne o glifo pelo `Config.Mode` de `app.ConfigEvent`. No Windows, o Gio responde ao hit test apenas com bordas de redimensionamento e área de título; sem moldura nativa, o menu Snap Layouts sobre o botão de maximizar não aparece. Se ele for necessário, mantenha a moldura nativa.
- **Corpo:** use `layout.Flex{Axis: layout.Vertical}` na raiz, `layout.Rigid` nas barras fixas e `layout.Flexed(1, ...)` na área do conteúdo rolável. Zere `gtx.Constraints.Min` quando um filho não deve ser forçado a ocupar tudo. Arredonde só o canto da página com `clip.RRect` e apenas `NW`.
- **Escala:** use `unit.Dp` para layout e `unit.Sp` para texto; `gtx.Dp` e `gtx.Sp` aplicam DPI e escala de fonte.

## Conteúdo e estado

- **Tipografia:** defina, por exemplo, `th.Face = "Segoe UI Variable Text, Segoe UI"`. O shaper padrão carrega as fontes do sistema; confira na janela qual família e qual peso semibold foram de fato resolvidos e, se a variável falhar, fique com Segoe UI. Use `material.Label(th, size, txt)` e aplique `LineHeight` no `LabelStyle`. Os atalhos `material.H1`…`Caption` seguem a escala do Material, não a do Windows.
- **Ícones:** desenhe o codepoint de Segoe Fluent Icons num rótulo com essa família. O Gio não renderiza SVG: converta glifos Fluent em SVG para `clip.Path` ou IconVG (`widget.NewIcon`). Dê o nome acessível com `semantic.LabelOp`. Use `pointer.CursorPointer` em links e `pointer.CursorText` na edição.
- **Componentes:** os widgets de `widget/material` seguem o Material Design. Estilize-os ou componha os controles do app sobre `widget.Clickable`, `widget.Editor`, `widget.Bool`, `widget.Enum`, `widget.Float` e `widget.List`.
- **Estado:** guarde-o em structs que sobrevivem entre quadros, com tags estáveis por item. Durante uma transição, e só enquanto ela durar, peça novos quadros com `gtx.Execute(op.InvalidateCmd{At: ...})`.
- **Foco em campos:** o Gio só troca o foco por `key.FocusCmd`; clicar numa área vazia ou num botão mantém o foco no `widget.Editor`. Registre na raiz da janela, envolvendo todo o conteúdo, um handler de `pointer.Press` e trate os eventos dele antes de desenhar os widgets, executando `gtx.Execute(key.FocusCmd{})`. O campo clicado no mesmo quadro retoma o foco no próprio `Update`. Trate Enter com `widget.SubmitEvent`.

## Controles

- **TextBox e busca:** `material.Editor` não desenha borda nem fundo; pinte a moldura e o fundo no componente do app. Detecte a edição com `gtx.Focused(&editor)` e pinte a linha de destaque depois do editor, num `layout.Stack` ou com `op.Offset`.
- **Anel de foco:** desenhe-o com `clip.Stroke` sobre `clip.UniformRRect` depois do controle. O `widget.Clickable` não toma o foco ao ser clicado, então nele o foco vem de Tab ou de `key.FocusCmd`; o `widget.Editor` toma o foco ao ser clicado.
- **Listas e tabelas:** em listas longas, use `layout.List` (ou `material.List`), que só faz layout dos itens visíveis e aceita alturas variáveis.
- **Rolagem:** `layout.List` rola, mas não desenha a barra. Use `material.List` com um `widget.List` persistente por região; ele mostra o indicador sempre que há excesso e o remove quando tudo cabe. Para outra superfície, use `material.Scrollbar` com um `widget.Scrollbar` e aplique `ScrollDistance()` ao deslocamento dela. No modo automático, mantenha o indicador fino em repouso e expanda-o alternando `Indicator.MinorWidth` com `TrackHovered()` e `IndicatorHovered()`.
- **Menu e flyout:** o Gio não tem sombra pronta; aproxime com alguns `clip.UniformRRect` translúcidos atrás da camada. Grave a camada com `op.Record` e desenhe-a com `op.Defer`, fora do recorte da lista. Um véu transparente com handler próprio sob a camada fecha o menu sem permitir que o clique atravesse.
