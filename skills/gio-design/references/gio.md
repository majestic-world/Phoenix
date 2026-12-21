# Implementação em Go e Gio

Confira o `go.mod`, a versão resolvida (`go list -m gioui.org`) e o código dos widgets que o app já usa. Os nomes abaixo correspondem a `gioui.org` v0.10.3. Adapte nomes e imports à versão instalada. O Gio é imediato: cada quadro chama o `Layout` da janela, que processa eventos com `gtx.Event` e reconstrói as operações. Guarde o estado dos widgets (`widget.Clickable`, `widget.Editor`, `widget.List`) em structs que sobrevivem entre quadros.

## Espaço e texto

- Embuta os arquivos de Inter dos pesos usados com `//go:embed`, leia cada um com `opentype.ParseCollection` e entregue as faces ao shaper do tema. Trate a falha de leitura. Confira o nome de família que o arquivo declara; `th.Face` precisa coincidir com ele. Sem `text.NoSystemFonts()`, o shaper ainda recorre às fontes do sistema para glifos ausentes.

```go
//go:embed fonts/Inter-Regular.ttf fonts/Inter-Medium.ttf fonts/Inter-SemiBold.ttf
var interFiles embed.FS

func newTheme() (*material.Theme, error) {
	var faces []font.FontFace
	for _, name := range []string{"Inter-Regular.ttf", "Inter-Medium.ttf", "Inter-SemiBold.ttf"} {
		data, err := interFiles.ReadFile("fonts/" + name)
		if err != nil {
			return nil, err
		}
		ff, err := opentype.ParseCollection(data)
		if err != nil {
			return nil, fmt.Errorf("%s: %w", name, err)
		}
		faces = append(faces, ff...)
	}
	th := material.NewTheme()
	th.Shaper = text.NewShaper(text.WithCollection(faces))
	th.Face = "Inter"
	th.TextSize = 14
	return th, nil
}
```

- Texto em `unit.Sp`, layout em `unit.Dp`. O Gio converte com `gtx.Sp(...)` e `gtx.Dp(...)` e aplica DPI e escala de fonte do sistema uma única vez. Para uma escala própria, use `unit.Sp(max(base*scale, 13))` com valores `float32`. Os atalhos de `material` (`Caption` = 12/16, `Overline` = 10/16, `Body2` e `Subtitle2` = 14/16 de `th.TextSize`) caem abaixo de 13 com `TextSize` 14; prefira `material.Label(th, size, txt)` com o tamanho calculado. Recalcule entrelinha e altura dos alvos com o texto.
- Em um documento, ajuste primeiro largura de linha e entrelinha. Em linhas repetidas, alinhe valores pela unidade e preserve a coluna de comparação. Para truncar, use `MaxLines = 1` no `LabelStyle` (o `Truncator` padrão é `…`), mantenha a parte distintiva e ofereça acesso ao valor completo. Alinhe o centro óptico do ícone ao texto e aumente o alvo sem aumentar o glifo.
- Para um cabeçalho fixo sobre um corpo flexível, use `layout.Flex{Axis: layout.Vertical}` com `layout.Rigid` no cabeçalho e `layout.Flexed(1, ...)` no corpo. As restrições descem do pai: zere `gtx.Constraints.Min` quando o filho não deve ser forçado a ocupar tudo. Use `layout.Flex` horizontal para regiões lado a lado. Defina quando recolher a lateral pela soma das larguras úteis, incluindo texto ampliado e barras. Preserve o acesso por menu ou comando de retorno.
- Com título integrado (`app.Decorated(false)`), marque só o espaço livre com `system.ActionInputOp(system.ActionMove)` dentro de um `clip.Rect`. Mantenha controles e comandos fora dessa área. Acione minimizar, maximizar, restaurar e fechar com `w.Perform(system.Action...)` e leia o estado em `app.ConfigEvent` (`Config.Mode == app.Maximized`). Limite separadores a regiões distintas, sem traçar o perímetro de controles.

## Controles sem contorno

Inspecione a cadeia completa de pintura. Procure `widget.Border`, `clip.Stroke`, sombras, ícones vazados e desenho manual. Faça a correção no componente compartilhado que pinta o efeito. Uma moldura externa limpa ainda pode conter um campo com borda interna. Confira caixas de seleção, seletores, switches, atalhos, botões de ícone e itens de menu além dos campos e botões principais.

- **Campo.** `material.Editor` não desenha borda nem fundo. Pinte a superfície do campo com `layout.Background` e `clip.UniformRRect` e troque o preenchimento com `gtx.Focused(&editor)`. Evite o `TextField` de `gioui.org/x/component`, que desenha moldura e rótulo flutuante. Preserve seleção, IME e cursor de inserção.
- **Botão.** `material.Button` e `material.Clickable` usam a mesma camada para hover e foco, e não definem cursor. Centralize um componente de ação do app sobre `widget.Clickable` com precedência explícita de estado, cursor e semântica.
- **Outros controles.** `material.CheckBox` e `RadioButton` desenham o estado desmarcado com ícone vazado; troque `th.Icon.CheckBoxUnchecked` e `RadioUnchecked` por superfícies preenchidas. `material.Switch` desenha sombra no seletor; use um switch próprio. Use marca de seleção, posição do seletor ou ícone de expansão. Para erros, associe a mensagem ao campo, preserve o conteúdo e mantenha o foco perceptível. Não oculte um anel com outra camada.

```go
type Action struct{ Click widget.Clickable }

func (a *Action) Layout(gtx layout.Context, th *material.Theme, c Colors, label string, enabled bool) layout.Dimensions {
	if !enabled {
		gtx = gtx.Disabled()
	}
	bg, ink := c.Idle, c.Label
	switch {
	case !enabled:
		ink = c.Disabled
	case gtx.Focused(&a.Click):
		bg, ink = c.Focus, c.OnFocus
	case a.Click.Pressed():
		bg = c.Pressed
	case a.Click.Hovered():
		bg = c.Hover
	}
	return a.Click.Layout(gtx, func(gtx layout.Context) layout.Dimensions {
		if enabled {
			pointer.CursorPointer.Add(gtx.Ops)
		}
		semantic.Button.Add(gtx.Ops)
		semantic.LabelOp(label).Add(gtx.Ops)
		return layout.Background{}.Layout(gtx,
			func(gtx layout.Context) layout.Dimensions {
				rect := image.Rectangle{Max: gtx.Constraints.Min}
				defer clip.UniformRRect(rect, gtx.Dp(6)).Push(gtx.Ops).Pop()
				paint.Fill(gtx.Ops, bg)
				return layout.Dimensions{Size: gtx.Constraints.Min}
			},
			func(gtx layout.Context) layout.Dimensions {
				return layout.Inset{Top: 6, Bottom: 6, Left: 12, Right: 12}.Layout(gtx, func(gtx layout.Context) layout.Dimensions {
					l := material.Body1(th, label)
					l.Color = ink
					return l.Layout(gtx)
				})
			},
		)
	})
}
```

O foco vence o hover porque a cor é escolhida antes de pintar; o hover nunca apaga o sinal. O `widget.Clickable` não toma o foco ao ser clicado, então nesse botão o foco vem de Tab ou de `key.FocusCmd`. Para seleção com foco, preserve o símbolo de seleção enquanto o fundo muda. Para foco sobre a ação primária, escolha um preenchimento perceptivelmente diferente do normal. Compare capturas do mesmo controle antes e depois de pressionar Tab.

## Foco e ativação

**Clicar fora de um campo de texto tira o foco dele.** No Gio, o foco só muda por `key.FocusCmd`. O `widget.Editor` se foca ao ser clicado, mas clicar numa área vazia, num texto ou num `widget.Clickable` não tira o foco dele: o cursor de inserção fica piscando até outro campo ser clicado. Sem anel de foco, isso aparece como um campo "preso" em foco. Registre uma única vez, na raiz da janela, um handler de pressão sobre a área inteira e trate os eventos dele **antes** de desenhar os widgets. Os filhos ficam dentro da área da raiz, então toda pressão também chega ao handler dela. A raiz limpa o foco e, se o clique caiu num campo, o `Update` desse campo, executado depois no mesmo quadro, devolve o foco a ele. Escape e o envio do campo também encerram a edição.

```go
type Window struct {
	root    bool // only its address is used, as the root event tag
	exclude widget.Editor
	// ...
}

func (w *Window) Layout(gtx layout.Context, th *material.Theme) layout.Dimensions {
	for {
		ev, ok := gtx.Event(
			pointer.Filter{Target: &w.root, Kinds: pointer.Press},
			key.Filter{Focus: &w.exclude, Name: key.NameEscape},
		)
		if !ok {
			break
		}
		switch ev.(type) {
		case pointer.Event, key.Event:
			gtx.Execute(key.FocusCmd{})
		}
	}
	for {
		ev, ok := w.exclude.Update(gtx)
		if !ok {
			break
		}
		if _, ok := ev.(widget.SubmitEvent); ok { // requires exclude.Submit = true
			// apply the value, then leave the field
			gtx.Execute(key.FocusCmd{})
		}
	}

	defer clip.Rect{Max: gtx.Constraints.Max}.Push(gtx.Ops).Pop()
	event.Op(gtx.Ops, &w.root)
	return w.content(gtx, th)
}
```

Não use um struct de tamanho zero como tag; endereços de valores de tamanho zero podem coincidir. Atalhos de janela registrados com `key.Filter` sem `Focus` continuam funcionando com o foco vazio. Para camadas modais, a raiz da camada repete o padrão dentro do próprio escopo. Teste na janela real: clique no campo, clique numa área vazia, num texto e num botão sem relação, e confirme que o cursor de inserção e o sinal de foco somem. Depois clique de um campo direto em outro e confirme que só o segundo fica focado.

Widgets entram na ordem de Tab ao filtrar `key.FocusFilter{Target: tag}`; `widget.Clickable` e `widget.Editor` já fazem isso. O `app.Window` move o foco com Tab e Shift+Tab quando nenhum handler consome a tecla, na ordem em que os handlers aparecem no layout. Leve o foco a um alvo com `gtx.Execute(key.FocusCmd{Tag: &alvo})`. Use como tag um ponteiro estável que identifique a ação ou o registro, mesmo quando a lista for reordenada.

- Associe botão, atalho e menu à mesma função e à mesma condição de disponibilidade. Em controles próprios, adicione `semantic.ClassOp`, `semantic.LabelOp` e ativação por teclado; o Gio 0.10.3 só repassa semântica à acessibilidade do Android, mas registre mesmo assim. `widget.Clickable` já gera clique com Enter e Espaço quando focado; não adicione um segundo caminho. Desabilitados (`gtx.Disabled()`) não recebem eventos nem executam por atalho.
- Na busca, deixe o campo com foco e mova a seleção pelas setas com `key.Filter{Focus: &busca, Name: key.NameDownArrow}`. Rode consultas em goroutines, descarte respostas de consultas anteriores por um contador de requisição e chame `w.Invalidate()` ao receber o resultado. Use a chave do resultado para atualizar a prévia. Mantenha o resultado ativo visível ajustando `list.Position`.
- Ao abrir um menu ou diálogo, guarde a tag de origem do foco, grave a camada com `op.Record` e desenhe-a com `op.Defer` para ficar acima do resto e fora do recorte da lista. Posicione perto do acionador sem sair da janela. Uma área de véu com handler próprio sob a camada impede que o clique atravesse para a linha atrás. Escape fecha a camada superior e devolve o foco à origem ou ao vizinho lógico se ela tiver desaparecido.
- Enquanto uma operação estiver em curso, evite envio duplicado e preserve o contexto. Diferencie carregamento, coleção vazia, filtro sem resultados e erro recuperável. Ofereça a ação pertinente a cada caso, como limpar o filtro ou repetir sem redigitar.
