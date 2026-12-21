# Rolagem por eixo

Para cada região, identifique quem conhece a extensão do conteúdo e quem altera a posição. Use a mesma fonte de métricas para roda, teclado, arraste e desenho. Inclua listas, abas, editores, menus, campos multilinha e diálogos. Considere cada eixo de forma independente.

| Excesso após layout | Visível desde o primeiro quadro, mesmo em repouso |
| --- | --- |
| Nenhum | Nenhuma barra nem área invisível de clique |
| Só horizontal | Trilho e indicador horizontais |
| Só vertical | Trilho e indicador verticais |
| Ambos | Dois trilhos e indicadores, sem disputa pelo canto |

Mantenha contraste legível em repouso. Hover e arraste podem reforçar o contraste. Remova temporizadores de ocultação. Reavalie ao filtrar, expandir, trocar dados, alterar a fonte, redimensionar ou mudar de tema.

## Lista com `material.List`

`layout.List` rola, mas não desenha barra. `material.List` desenha o indicador sempre que o conteúdo excede a área, sem esmaecer, e o remove quando tudo cabe. O trilho padrão é transparente: defina `Track.Color` com contraste visível. Guarde o `widget.List` no estado da view, um por região.

```go
type Results struct {
	list widget.List // List.Axis = layout.Vertical, set once
}

func (r *Results) Layout(gtx layout.Context, th *material.Theme, c Colors, rows []Row) layout.Dimensions {
	lst := material.List(th, &r.list)
	lst.Track.Color = c.ScrollTrack
	lst.Indicator.Color = c.ScrollThumb
	lst.Indicator.HoverColor = c.ScrollThumbHover
	return lst.Layout(gtx, len(rows), func(gtx layout.Context, i int) layout.Dimensions {
		return r.row(gtx, th, rows[i])
	})
}
```

- `layout.List` só faz layout dos itens visíveis e aceita alturas variáveis. O tamanho do indicador é estimado pela posição e pela média dos itens já vistos; com alturas muito desiguais, confira se ele não salta ao rolar.
- O `AnchorStrategy` padrão (`material.Occupy`) reserva a largura da barra. Com `material.Overlay`, reserve espaço para a última ação não ficar coberta.
- `widget.Editor` multilinha rola por conta própria e não expõe o deslocamento. Para mostrar a barra, coloque o editor como único item de um `material.List` vertical e mantenha o cursor de inserção visível ajustando `list.Position` com `editor.CaretCoords()`.
- Mantenha um `widget.List` distinto por região independente. Num grid com cabeçalho fixo, sincronize as colunas com o deslocamento horizontal do corpo.

## Conteúdo em dois eixos ou superfície própria

Use `material.Scrollbar(th, &state).Layout(gtx, axis, start, end)` por eixo, com `widget.Scrollbar` persistente. `start` e `end` são as frações visíveis do conteúdo, de 0 a 1. Após o layout, some `state.ScrollDistance()` (fração do conteúdo arrastada nesse quadro) ao seu deslocamento, multiplicando pela extensão total. Desenhe as barras depois do conteúdo e posicione-as com `layout.Stack` ou `op.Offset`.

1. Meça o conteúdo no mesmo quadro em que desenha a barra. Usar só a medida do quadro anterior pode esconder a barra inicial.
2. Por eixo, tome a extensão visível `V`, o deslocamento máximo `M` e a distância percorrida desde o início `d` na mesma unidade. Se `M <= 0`, retire a barra, encerre o arraste e libere a área de clique. Passe `start = d / (V + M)` e `end = (d + V) / (V + M)`.
3. Em desenho próprio, dado o comprimento útil `T` do trilho, limite o indicador a `L = min(T, max(min_thumb, T * V / (V + M)))`. Para curso `C = T - L`, pinte em `start + C * d / M`. Se o curso for nulo, mantenha o indicador visível e evite divisão por zero.
4. Ao pressionar o indicador, guarde a distância `grab` até o início dele. Se clicar no trilho para saltar, use `grab = L / 2`. Com curso positivo, calcule `d = M * clamp((pointer - start - grab) / C, 0, 1)`. Chame `gtx.Execute(op.InvalidateCmd{})` se precisar de outro quadro, acompanhe o arraste até soltar fora do trilho e impeça cliques nas linhas atrás. Encaminhe a roda ao corpo com `pointer.Filter{Kinds: pointer.Scroll}`.

Execute os [testes por região](verification.md) antes de concluir.
