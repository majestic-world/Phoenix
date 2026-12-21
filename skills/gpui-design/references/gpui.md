# Implementação em Rust e GPUI

Confira `Cargo.toml`, a versão resolvida e o código dos componentes que o app já usa. Os nomes abaixo correspondem a `gpui-pre` 0.3.15 como `gpui` e, onde indicado, a `gpui-kit` com `gpui-component` 0.12.0. Adapte nomes e imports à versão instalada. GPUI puro também atende ao fluxo.

## Espaço e texto

- Registre os arquivos de Inter, inclusive os pesos usados, em `cx.text_system().add_fonts(...)` antes de abrir a janela. Use os recursos empacotados com as licenças correspondentes. Trate a falha de registro. Confira a família interna da fonte e o que de fato foi resolvido na máquina de destino.
- Aplique `.font_family("Inter")` na raiz, configure a família do tema e confira raízes independentes de menus e diálogos. Verifique tamanhos aplicados pelo próprio componente, inclusive variantes pequenas. Para uma escala própria, use `px((base_px * text_scale).max(13.0))` com valores `f32`. Deixe o GPUI aplicar o DPI uma única vez. Recalcule entrelinha e altura dos alvos com o texto.
- Em um documento, ajuste primeiro largura de linha e entrelinha. Em linhas repetidas, alinhe valores pela unidade e preserve a coluna de comparação. Se um caminho precisar ser truncado, mantenha a parte distintiva e ofereça acesso ao valor completo. Alinhe o centro óptico do ícone ao texto e aumente o alvo sem aumentar o glifo.
- Para um cabeçalho fixo sobre um corpo flexível, use `div().size_full().flex().flex_col()`, `.flex_none()` no cabeçalho e `.flex_1().min_w_0().min_h_0()` nos ancestrais flexíveis do corpo. Use uma linha flexível para regiões lado a lado. Defina quando recolher a lateral pela soma das larguras úteis, incluindo texto ampliado e barras. Preserve o acesso por menu ou comando de retorno.
- Mantenha controles da janela e comandos fora da área de arraste de um título integrado. Preserve o comportamento nativo de mover, maximizar, restaurar e fechar. Limite separadores a regiões distintas, sem traçar o perímetro de controles.

## Controles sem contorno

Inspecione a cadeia completa de pintura. Procure `border`, `outline`, `ring`, `shadow`, `focus_style`, estilos de validação e desenho manual. Faça a correção na variante compartilhada que pinta o efeito. Uma moldura externa limpa ainda pode conter um campo com borda interna. Confira caixas de seleção, seletores, switches, atalhos, botões de ícone e itens de menu além dos inputs e botões principais.

No `gpui-component` 0.12.0, verifique estes pontos separadamente.

- **Tema.** Quando a política vale para o app inteiro, defina `theme.focus_ring = false` em `Theme::update` após inicialização e troca de tema. Forneça primeiro o sinal de foco alternativo. Em mudanças locais, limite os ajustes aos componentes afetados. Desligar o anel global ainda deixa bordas de variantes.
- **Input.** Comece com `.bordered(false).focus_bordered(false)`. Se a aparência vier de uma superfície própria, avalie `.appearance(false)` e forneça o fundo. Examine também `InputGroup`, prefixos, sufixos, botões de limpar e caminhos de erro. Use o foco do editor real para mudar o fundo do conjunto. Preserve seleção, IME e cursor de inserção.
- **Button.** A variante padrão pode adicionar bordas físicas. Use uma variante sem borda como `.ghost()` com `ButtonVariants`, desligue `.focus_ring(false)` com o trait `FocusableExt` e aplique `.cursor_pointer()` quando habilitado. Verifique o resultado depois dos estilos de variante, seleção e erro. Se a biblioteca repintar o contorno ou o cursor, centralize a alternativa no componente de ação do app.
- **Outros controles.** Remova traços também no estado desmarcado. Use superfícies distinguíveis, marca de seleção, posição do seletor ou ícone de expansão. Para erros, associe a mensagem ao campo, preserve o conteúdo e mantenha o foco perceptível. Não oculte um anel com outra camada.

## Foco e ativação

**Clicar fora de um campo de texto tira o foco dele.** O GPUI não faz isso sozinho: clicar numa área sem `track_focus` mantém o foco no input, e o cursor de inserção fica piscando até outro campo ser clicado. Sem anel de foco, isso aparece como um campo "preso" em foco. Em cada campo de texto, envolva o controle (campo, prefixos, botões internos e popups dele) num contêiner com `.on_mouse_down_out(...)` que chama `window.blur()` apenas se o `FocusHandle` do campo estiver focado. A guarda impede apagar o foco de outro campo que acabou de recebê-lo. Se o app depende de atalhos de janela, foque o `FocusHandle` da raiz da view em vez de `window.blur()`. Enter e Escape que confirmam ou cancelam a edição fazem o mesmo.

```rust
let input_focus = self.exclude_input.read(cx).focus_handle(cx);

div()
    .id("exclude-field")
    .on_mouse_down_out(cx.listener(move |_this, _event, window, cx| {
        if input_focus.is_focused(window) {
            window.blur();
            cx.notify();
        }
    }))
    .child(Input::new(&self.exclude_input))
```

Prefira centralizar isso no componente de campo do app, para que nenhum input fique sem a regra. Teste na janela real: clique no campo, clique numa área vazia, num texto e num botão sem relação, e confirme que o cursor de inserção e o sinal de foco somem. Depois clique em outro campo e confirme que ele recebe o foco.

Guarde o `FocusHandle` na entidade da view. Para participar da ordem de Tab no GPUI citado, configure o handle com `cx.focus_handle().tab_index(0).tab_stop(true)` dentro do grupo de navegação e use `.track_focus(&handle)` no alvo. Em componentes prontos, respeite o handle e a navegação já existentes. Um ID estável deve identificar a ação ou registro, mesmo quando a lista for reordenada.

Em `gpui-pre` 0.3.15, o `Div` pode aplicar hover após `.focus_visible(...)`. Inverter a ordem das chamadas no builder não resolve essa disputa. Uma opção é reservar o fundo para o foco enquanto o alvo está focado e ajustar apenas o conteúdo no hover. Este trecho estiliza uma ação habilitada dentro de `render`. As cores vêm do tema e o componente já fornece semântica, comando e tratamento de teclado.

```rust
let focused = self.apply_focus.is_focused(window);
let surface = if focused { colors.focus } else { colors.idle };
let ink = if focused { colors.on_focus } else { colors.label };

let apply = div()
    .id("apply")
    .track_focus(&self.apply_focus)
    .cursor_pointer()
    .bg(surface)
    .text_color(ink)
    .when(!focused, |button| {
        button.hover(|style| style.bg(colors.hover))
    });
```

Essa opção mantém o foco visível também após clique. Garanta nova pintura ao ganhar ou perder foco. Evite que `.active(...)` ou hover do grupo apaguem o sinal. Para seleção com foco, preserve o símbolo de seleção enquanto o fundo muda. Para foco sobre a ação primária, escolha um preenchimento perceptivelmente diferente do normal. Compare capturas do mesmo controle antes e depois de pressionar Tab.

- Associe botão, atalho e menu ao mesmo comando e à mesma condição de disponibilidade. Em controles próprios, forneça papel, nome acessível e ativação por teclado. Confira se Enter ou Espaço já gera clique antes de adicionar um segundo caminho. Desabilitados não executam por clique, atalho ou propagação ao pai.
- Na busca, deixe o campo com foco e mova a seleção pelas setas. Descarte respostas assíncronas de consultas anteriores. Use a chave do resultado para atualizar a prévia e `cx.notify()` após mudar o estado da view. Mantenha o resultado ativo visível.
- Ao abrir um menu ou diálogo, guarde a origem do foco, posicione a camada perto do acionador sem sair da janela e limite a navegação ao escopo adequado. Escape fecha a camada superior e devolve o foco à origem ou ao vizinho lógico se ela tiver desaparecido. Um clique interno não deve acionar a linha atrás.
- Enquanto uma operação estiver em curso, evite envio duplicado e preserve o contexto. Diferencie carregamento, coleção vazia, filtro sem resultados e erro recuperável. Ofereça a ação pertinente a cada caso, como limpar o filtro ou repetir sem redigitar.
