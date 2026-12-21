# Rolagem por eixo

Para cada região, identifique quem conhece a extensão do conteúdo e quem altera a posição. Use a mesma fonte de métricas para roda, teclado, arraste e desenho. Inclua listas virtuais, abas, editores, menus, campos multilinha e diálogos. Considere cada eixo de forma independente.

| Excesso após layout | Visível desde o primeiro quadro, mesmo em repouso |
| --- | --- |
| Nenhum | Nenhuma barra nem área invisível de clique |
| Só horizontal | Trilho e indicador horizontais |
| Só vertical | Trilho e indicador verticais |
| Ambos | Dois trilhos e indicadores, sem disputa pelo canto |

Mantenha contraste legível em repouso. Hover e arraste podem reforçar o contraste. Remova temporizadores de ocultação. Reavalie ao filtrar, expandir, trocar dados, alterar a fonte, redimensionar ou mudar de tema.

## Barra fornecida pela biblioteca

`.overflow_y_scroll()` e `.overflow_x_scroll()` permitem deslocamento. Confira separadamente se há uma barra desenhada. Se o componente já fornece uma, configure-a e evite a duplicação.

Com `gpui-kit` 0.12.0 e o recurso `component`, use `ScrollbarMode::Always` no tema inicial e ao trocá-lo, no escopo adequado. Monte a barra no pai fixo e passe ao corpo o mesmo `ScrollHandle` persistente. Exemplo de uma região vertical única em um layout com altura limitada.

```rust
use gpui::{App, ScrollHandle, div, prelude::*};
use gpui_kit::component::{
    Theme,
    scroll::{ScrollableElement, ScrollbarMode},
};

fn configure_scrollbars(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.scrollbar_mode = ScrollbarMode::Always;
    });
}

fn results(handle: &ScrollHandle, rows: impl IntoElement) -> impl IntoElement {
    div()
        .id("results-area")
        .relative()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .id("results-body")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(handle)
                .child(rows),
        )
        .vertical_scrollbar(handle)
}
```

- Para X, combine overflow horizontal com `.horizontal_scrollbar(handle)`. Para X e Y, use `.overflow_scroll()` e `.scrollbar(handle, ScrollbarAxis::Both)`, importando `ScrollbarAxis` de `scroll`. Confira o resultado por eixo, inclusive se a barra for sobreposta. Reserve espaço para a última ação não ficar coberta.
- Para linhas de altura uniforme, renderize apenas o intervalo solicitado por `uniform_list`. Use a própria lista como corpo e o mesmo `UniformListScrollHandle` na lista e na barra. Com alturas variáveis, use as métricas reais da lista. Evite outro contêiner rolável no mesmo eixo.
- Mantenha IDs e handles distintos por região independente. Num grid com cabeçalho fixo, sincronize as colunas com o deslocamento horizontal do corpo. Se a barra ocupar largura, recalcule o espaço vertical e horizontal até estabilizar quais eixos excedem a área.

## GPUI puro ou superfície própria

1. Use um componente por eixo sobre um pai fixo, após o conteúdo na ordem de pintura. Obtenha métricas em `prepaint` após o corpo na mesma passagem. Ler apenas o quadro anterior pode esconder a barra inicial. Para um `ScrollHandle`, consulte `max_offset()` e `offset()`. Para desenho próprio, leia diretamente o modelo.
2. Por eixo, tome a extensão visível `V`, o deslocamento máximo `M` e a distância percorrida desde o início `d` na mesma unidade. Se `M <= 0`, retire a barra, encerre o arraste e libere a área de clique. Para offset negativo, use `d = clamp(-offset, 0, M)`.
3. Dado o comprimento útil `T` do trilho, limite o comprimento do indicador a `L = min(T, max(min_thumb, T * V / (V + M)))`. Para curso `C = T - L`, pinte em `start + C * d / M`. Se o curso for nulo, mantenha o indicador visível e evite divisão por zero.
4. Ao pressionar o indicador, guarde a distância `grab` até o início dele. Se clicar no trilho para saltar, use `grab = L / 2`. Com curso positivo, escreva no modelo `d = M * clamp((pointer - start - grab) / C, 0, 1)`, restaurando o sinal correto. Invalide a view, acompanhe o arraste até soltar fora do trilho e impeça cliques nas linhas atrás. Encaminhe a roda ao corpo.

Execute os [testes por região](verification.md) antes de concluir.
