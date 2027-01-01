# GPUI

Trechos conferidos com `gpui-pre` 0.3.15 e `gpui-kit`/`gpui-component` 0.12.0. Em outra versão, confira nomes e assinaturas.

## Tire os contornos nativos

GPUI puro não desenha contorno: todo contorno vem do seu código ou do `gpui-component`. Nele, **`theme.focus_ring = false` sozinho não resolve**: o anel vira uma linha de 1 px na cor `theme.ring`. Apague também as cores, na inicialização e **depois de cada `Theme::change`**, que restaura as originais:

```rust
use gpui::{App, transparent_black};
use gpui_kit::component::{Theme, scroll::ScrollbarMode};

pub fn remove_native_outlines(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.focus_ring = false;
        theme.ring = transparent_black();
        theme.input = transparent_black();
        theme.scrollbar_mode = ScrollbarMode::Always;
    });
}
```

`theme.input` é a borda de campos, seletores e botões padrão. No modo escuro, o fundo nativo deles também sai dela: por isso dê sempre um fundo explícito ao controle. Mantenha `theme.border`, que pinta separadores.

O tema não alcança tudo. Trate cada componente no wrapper do app:

| Componente | O que sobra | Como tirar |
| --- | --- | --- |
| `Button` | Linha interna de foco nos botões preenchidos, na cor do texto | `.focus_ring(false)`, do trait `FocusableExt`. Use `.ghost()` ou `.primary()`, nunca `.outline()`. Pinte o foco pelo fundo. |
| `Input` | Borda em repouso e no foco | `.bordered(false).focus_bordered(false)` e `.bg(...)` próprio. |
| `NumberInput`, `Select`, `Combobox` | Moldura da aparência padrão | `.appearance(false)` e fundo no wrapper. |
| `InputGroup` | Borda vermelha em `invalid` | Não use `invalid`; mostre a mensagem de erro abaixo. |
| `Checkbox`, `Radio` | Com `theme.input` transparente, o desmarcado some no escuro | Indicador próprio, preenchido nos dois estados. |
| `Slider` | Anel em volta do disco | Coberto por `theme.ring`; confira ao arrastar. |
| `Kbd` | Caixa em volta da tecla com `.outline()` | Texto simples. |

**Busca de verificação.** Todo resultado precisa ser separador de um lado só:

```sh
rg -n "\.border(_[0-9xytrbl]|\()|\.outline\(|focus_ring\(true|bordered\(true|border_color|BoxShadow|\.shadow_xs" src -g "*.rs"
```

## Campo e botão

Centralize os dois no app. O campo também trata o clique fora: o GPUI não tira o foco sozinho. A condição evita apagar o foco de outro campo que acabou de recebê-lo.

```rust
pub fn text_field(state: &Entity<InputState>, colors: &Colors, window: &Window, cx: &App) -> Div {
    let focus = state.focus_handle(cx);
    let fill = if focus.is_focused(window) { colors.field_focus } else { colors.field };
    div()
        .on_mouse_down_out(move |_, window, cx| {
            if focus.is_focused(window) {
                window.blur(cx);
            }
        })
        .child(Input::new(state).bordered(false).focus_bordered(false).bg(fill).rounded(px(10.)))
}

pub fn action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    focus: &FocusHandle,
    colors: &Colors,
    window: &Window,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    let keyboard = focus.is_focused(window) && window.last_input_was_keyboard();
    let hover = colors.hover;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .track_focus(focus)
        .cursor_pointer()
        .h(px(34.)).px(px(14.)).flex().items_center().rounded(px(8.))
        .bg(if keyboard { colors.focus } else { colors.idle })
        .text_color(colors.label)
        .when(!keyboard, |button| button.hover(move |style| style.bg(hover)))
        .on_click(on_click)
        .child(label)
}
```

- O GPUI aplica `.hover(...)` depois de `.focus_visible(...)`, em qualquer ordem de chamada. Por isso o botão acima só registra hover quando não tem foco por teclado.
- Crie o foco com `cx.focus_handle().tab_index(0).tab_stop(true)` e guarde-o na view.
- Inclua prefixos, botões internos e popups do campo no mesmo contêiner do `on_mouse_down_out`. Se o app depende de atalhos de janela, foque a raiz da view em vez de usar `blur`. Trate Escape e, em uma linha, Enter do mesmo modo.

## Janela, texto e rolagem

- **Layout:** `div().size_full().flex().flex_col()` na raiz, `.flex_none()` nas barras fixas e `.flex_1().min_w_0().min_h_0()` em cada ancestral flexível do conteúdo que rola.
- **Inter:** registre os arquivos com `cx.text_system().add_fonts(...)` antes de abrir a janela e defina a família na raiz e no tema, para alcançar menus e diálogos. Para escala própria, use `px((base * scale).max(13.))`; o GPUI aplica o DPI.
- **Título integrado:** mantenha botões fora da área de arraste e preserve mover, maximizar e fechar nativos.
- **Rolagem:** `.overflow_y_scroll()` rola, mas não desenha a barra. Com o kit, ponha a barra no pai fixo e compartilhe um `ScrollHandle` persistente por região:

  ```rust
  div().relative().flex_1().min_w_0().min_h_0()
      .child(div().id("results").size_full().overflow_y_scroll().track_scroll(handle).child(rows))
      .vertical_scrollbar(handle) // trait ScrollableElement
  ```

  Em linhas de altura uniforme, use `uniform_list` como corpo, com o handle dela também na barra. Sem o kit, obtenha as métricas em `prepaint`, com `max_offset()` e `offset()` do handle; o offset é negativo.
- **Atualização:** chame `cx.notify()` ao mudar o estado da view.
