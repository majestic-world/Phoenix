# Gio

Trechos conferidos com `gioui.org` v0.10.3. Em outra versão, confira nomes e assinaturas. Guarde `widget.Clickable`, `widget.Editor` e `widget.List` em structs que sobrevivem entre quadros.

## Tire os contornos nativos

O Gio desenha pouco contorno sozinho; quase sempre ele vem de `widget.Border` ou `clip.Stroke` no código do app. Não use nenhum dos dois em volta de um controle.

| Componente | O que ele desenha | Como tirar |
| --- | --- | --- |
| `component.TextField` (`gioui.org/x`) | Moldura animada e rótulo flutuante | Use `material.Editor`, que não tem borda nem fundo, sobre uma superfície preenchida. |
| `material.CheckBox`, `RadioButton` | Ícone vazado quando desmarcado e halo em hover e foco | Indicador próprio, preenchido nos dois estados, sobre `widget.Bool` ou `widget.Enum`. |
| `material.Switch` | Sombra em volta do disco e halo em hover e foco | Interruptor próprio sobre `widget.Bool`. |
| `material.Button`, `Clickable` | Sem contorno, mas hover e foco são iguais e não há cursor de mão | Componente de ação próprio, abaixo. |

**Busca de verificação.** Todo resultado precisa ser separador ou desenho de conteúdo, como um ícone ou gráfico:

```sh
rg -n "widget\.Border|clip\.Stroke|component\.TextField|material\.(CheckBox|RadioButton|Switch)\(" -g "*.go"
```

## Campo e botão

```go
func surface(gtx layout.Context, fill color.NRGBA, radius unit.Dp, inset layout.Inset, w layout.Widget) layout.Dimensions {
	return layout.Background{}.Layout(gtx,
		func(gtx layout.Context) layout.Dimensions {
			size := gtx.Constraints.Min
			defer clip.UniformRRect(image.Rectangle{Max: size}, gtx.Dp(radius)).Push(gtx.Ops).Pop()
			paint.Fill(gtx.Ops, fill)
			return layout.Dimensions{Size: size}
		},
		func(gtx layout.Context) layout.Dimensions { return inset.Layout(gtx, w) },
	)
}

func field(gtx layout.Context, th *material.Theme, c Colors, editor *widget.Editor, hint string) layout.Dimensions {
	fill := c.Field
	if gtx.Focused(editor) {
		fill = c.FieldFocus
	}
	return surface(gtx, fill, 10, layout.Inset{Top: 8, Bottom: 8, Left: 12, Right: 12}, func(gtx layout.Context) layout.Dimensions {
		gtx.Constraints.Min.X = gtx.Constraints.Max.X // an empty editor is otherwise too narrow to click
		e := material.Editor(th, editor, hint)
		e.TextSize, e.Color, e.HintColor = 14, c.Label, c.Hint
		return e.Layout(gtx)
	})
}

func action(gtx layout.Context, th *material.Theme, c Colors, click *widget.Clickable, label string, enabled bool) layout.Dimensions {
	if !enabled {
		gtx = gtx.Disabled()
	}
	fill, ink := c.Idle, c.Label
	switch {
	case !enabled:
		ink = c.Disabled
	case gtx.Focused(click):
		fill = c.Focus
	case click.Pressed():
		fill = c.Pressed
	case click.Hovered():
		fill = c.Hover
	}
	return click.Layout(gtx, func(gtx layout.Context) layout.Dimensions {
		if enabled {
			pointer.CursorPointer.Add(gtx.Ops)
		}
		semantic.Button.Add(gtx.Ops)
		semantic.LabelOp(label).Add(gtx.Ops)
		return surface(gtx, fill, 8, layout.Inset{Top: 8, Bottom: 8, Left: 14, Right: 14}, func(gtx layout.Context) layout.Dimensions {
			l := material.Label(th, 13, label)
			l.Color = ink
			return l.Layout(gtx)
		})
	})
}
```

O foco vence o hover porque a cor é escolhida antes de pintar. O `widget.Clickable` não toma o foco ao ser clicado e já ativa com Enter e Espaço.

## Clique fora do campo

No Gio, o foco só muda por `key.FocusCmd`: clicar numa área vazia ou num botão deixa o campo focado. Registre um handler na raiz da janela e trate os eventos **antes** de desenhar os widgets. Se o clique caiu em um campo, ele retoma o foco no mesmo quadro.

```go
type Window struct {
	root bool // only its address is used, as the event tag
	name widget.Editor
}

func (w *Window) Layout(gtx layout.Context, th *material.Theme) layout.Dimensions {
	for {
		_, ok := gtx.Event(
			pointer.Filter{Target: &w.root, Kinds: pointer.Press},
			key.Filter{Focus: &w.name, Name: key.NameEscape},
		)
		if !ok {
			break
		}
		gtx.Execute(key.FocusCmd{})
	}
	defer clip.Rect{Max: gtx.Constraints.Max}.Push(gtx.Ops).Pop()
	event.Op(gtx.Ops, &w.root)
	return w.content(gtx, th)
}
```

Não use struct vazio como tag: endereços de valores de tamanho zero podem coincidir. Para Enter em uma linha, ligue `editor.Submit` e execute o mesmo comando ao receber `widget.SubmitEvent`. Em camada modal, repita o padrão na raiz dela.

## Janela, texto e rolagem

- **Layout:** `layout.Flex{Axis: layout.Vertical}` na raiz, `layout.Rigid` nas barras fixas e `layout.Flexed(1, ...)` no conteúdo. Zere `gtx.Constraints.Min` quando o filho não deve ocupar tudo.
- **Inter:** embuta os arquivos com `//go:embed`, leia-os com `opentype.ParseCollection`, entregue as faces a `text.NewShaper(text.WithCollection(faces))` e defina `th.Face = "Inter"`. Use `unit.Sp` no texto, com `max(base*scale, 13)`, e `material.Label(th, size, txt)`: `Caption`, `Overline`, `Body2` e `Subtitle2` ficam abaixo de 13 com `TextSize` 14.
- **Título integrado:** com `app.Decorated(false)`, marque só o espaço livre com `system.ActionInputOp(system.ActionMove)` e acione os botões com `w.Perform(...)`.
- **Rolagem:** `layout.List` não desenha barra. Use `material.List` com um `widget.List` persistente por região e dê cor visível a `Track.Color`, que é transparente por padrão. Em outra superfície, use `material.Scrollbar` e aplique `ScrollDistance()` ao seu deslocamento.
- **Camadas:** grave menu ou diálogo com `op.Record` e desenhe-o com `op.Defer`. Um véu com handler próprio sob a camada impede que o clique atravesse.
- **Atualização:** rode trabalho lento em goroutine e chame `w.Invalidate()` ao receber o resultado.
