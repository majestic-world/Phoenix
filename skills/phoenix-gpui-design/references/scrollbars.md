# Rolagem em GPUI

**Contrato:** se há deslocamento possível no eixo, o trilho e o indicador arrastável ficam visíveis mesmo sem foco, com o ponteiro fora da região e após inatividade. Hover e arraste só aumentam o contraste. Oculte a barra apenas no eixo cujo conteúdo cabe por inteiro. Zoom de câmera e navegação livre em uma cena não são rolagem de documento.

`overflow_y_scroll()` e `overflow_x_scroll()` habilitam a rolagem, mas não desenham uma barra por conta própria. Antes de adicionar uma, confira se o componente já desenha a sua. Escolha uma implementação por região conforme as dependências do projeto.

## Com gpui-kit

No Phoenix, `gpui-kit` 0.12 com `gpui-pre` usa `ScrollbarMode::Always`. Confira os nomes na versão instalada. Aplique a política após inicializar o tema e após cada troca de tema, para não herdar a ocultação automática do sistema.

```rust
use gpui::App;
use gpui_kit::component::{Theme, scroll::ScrollbarMode};

fn configure_scrollbars(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.scrollbar_mode = ScrollbarMode::Always;
    });
}
```

A política determina **quando** mostrar a barra; ainda é preciso montá-la. Para um corpo vertical, use um `ScrollHandle` persistente da view. O conteúdo rola no filho; a barra fica no pai fixo, com o mesmo handle. Exemplo para uma única região de propriedades:

```rust
use gpui::{IntoElement, ScrollHandle, div, prelude::*};
use gpui_kit::component::scroll::ScrollableElement;

fn properties(scroll: &ScrollHandle, content: impl IntoElement) -> impl IntoElement {
    div()
        .id("properties-area")
        .relative()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .child(
            div()
                .id("properties-body")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .child(content),
        )
        .vertical_scrollbar(scroll)
}
```

- Para `uniform_list`, substitua o filho pelo próprio `uniform_list(...).track_scroll(handle).size_full()` e use seu `UniformListScrollHandle` na barra. Uma segunda área rolável externa separaria a posição real da posição exibida.
- Para um eixo horizontal, use o overflow correspondente e `.horizontal_scrollbar(handle)`. Para dois eixos, habilite ambos no corpo e use `.scrollbar(handle, ScrollbarAxis::Both)` no pai, com `ScrollbarAxis` do módulo `scroll`.
- Mantenha IDs e handles distintos por painel ou aba independente. Deixe cabeçalhos, filtros e totais fora do corpo rolável. Se a barra for sobreposta, reserve espaço no conteúdo para não cobrir a última linha, coluna ou ação.

## Com GPUI puro ou desenho próprio

Reutilize a barra do projeto ou crie um único componente por eixo, parametrizado pela fonte de métricas. No Patch Builder, a lista virtual e um `canvas` irmão compartilham o deslocamento real. Em um editor ou terminal com desenho próprio, use as métricas do documento ou histórico, não um segundo contêiner rolável.

1. Posicione o trilho na borda direita ou inferior do pai `relative()`, depois do conteúdo na ordem de pintura. Reserve 12–14 px para o alvo, com indicador arredondado de 6–8 px de espessura. No grafite, use trilho `#222222`, indicador `#939393`, hover `#B3B3B3` e arraste `#D9D9D9`.
2. Meça no `prepaint` depois do conteúdo, inclusive no primeiro quadro. Use o `max_offset()` do handle efetivo ou o limite do modelo. Recalcule após redimensionamento, filtro, expansão de árvore, mudança de fonte e chegada de dados. Se aparecem os dois eixos, desconte o espaço ocupado por cada barra e deixe livre o encontro no canto.
3. Para cada eixo, use a mesma unidade para extensão visível `V` e deslocamento máximo `M`. Se `M <= 0`, remova a área de clique e encerre o arraste. Caso contrário, normalize a distância desde o início para `d` entre `0` e `M`. No `ScrollHandle` com offset negativo, `d = -offset`; no histórico de terminal contado a partir do fim, `d = M - linhas_recuadas`.
4. Para comprimento útil `T` do trilho em pixels, calcule `L = min(T, max(24, T * V / (V + M)))` e `curso = T - L`. Desenhe o indicador de comprimento `L` em `início + curso * d / M`. Se o trilho for curto demais para ter curso, mantenha o indicador visível e não divida por zero.
5. No clique sobre o indicador, guarde a distância do ponteiro à sua borda inicial. No clique no trilho, use `L / 2` e salte para a posição. Para `curso > 0`, aplique `d = M * clamp((ponteiro - início - distância) / curso, 0, 1)` ao modelo original, invertendo a conversão de sinal. Continue o arraste fora do trilho até soltar, sem acionar a linha abaixo. A roda sobre a barra deve alcançar o conteúdo. Invalide a view quando a posição mudar.

## Verificação por região

- Abra com conteúdo maior que a área disponível. Observe antes de mover o ponteiro, depois de afastá-lo e após alguns segundos sem interação. Verifique também após trocar de tema, se disponível.
- Use roda, teclado, clique no trilho e arraste até as duas extremidades. A posição deve acompanhar o conteúdo nos dois sentidos, inclusive ao soltar fora da barra.
- Teste excesso vertical, horizontal e simultâneo nos eixos suportados. Vá ao fim: última linha e última coluna legíveis e clicáveis. Role um painel e confirme que os outros mantêm a posição.
- Redimensione ou filtre até o conteúdo caber e volte a exceder a área. A barra deve desaparecer e reaparecer sem depender de hover nem deixar um alvo invisível.
