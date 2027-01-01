# WinUI em GPUI

APIs e limites de Rust e GPUI para o visual descrito na [skill](../SKILL.md), no [tema](theme.md) e nos [controles](controls.md).

## Janela

- **Tema:** na tabela de cores, valores de 6 dígitos usam `rgb(0xRRGGBB)`; os de 8 usam `rgba(0xRRGGBBAA)`. Em modo automático, siga a aparência da janela.
- **Base:** no Windows compatível, use `WindowBackgroundAppearance::MicaBackdrop` para janelas comuns e `MicaAltBackdrop` para uma faixa de abas integrada. No backend `gpui-pre-windows` 0.3.15, o caminho via DWM exige build 22621 ou posterior. Se faltar suporte ou o efeito estiver desativado, pinte a base sólida. Um menu desenhado dentro da view não recebe automaticamente o efeito do compositor da janela; nesse caso, use o fundo sólido do menu.
- **Título:** para título próprio no Windows, use `TitlebarOptions` com `appears_transparent: true`. Marque o arraste com `WindowControlArea::Drag` e os botões com `Min`, `Max` e `Close`. Preserve o hit test do sistema, que também fornece o Snap Layouts, sem disparar o mesmo comando duas vezes.
- **Corpo:** use `div().size_full().flex().flex_col()` na raiz, `flex_none()` nas barras fixas e `flex_1().min_w_0().min_h_0()` em cada ancestral flexível do conteúdo rolável.
- **Escala:** use `px()` lógicos; o GPUI aplica o DPI.

## Conteúdo e estado

- **Tipografia:** defina a família na raiz e no tema dos componentes.
- **Ícones:** na falta de Segoe Fluent Icons, use SVG Fluent equivalente.
- **Estado:** guarde-o na entidade da view.
- **Foco em campos:** envolva o campo num contêiner com `.on_mouse_down_out(...)` que chama `window.blur()` se o `FocusHandle` do campo estiver focado, ou que foca a raiz da view quando houver atalhos de janela.

## Controles

- **TextBox e busca:** pinte a linha de destaque numa camada absoluta ou sobreposta.
- **Listas e tabelas:** em listas longas de altura fixa, use `uniform_list` e renderize só o intervalo solicitado. Não fixe a altura virtual se uma linha puder quebrar em várias.
- **Rolagem:** `overflow_y_scroll()` habilita o deslocamento, não desenha a barra. Compartilhe o mesmo handle persistente entre conteúdo e barra, um por região. Para `uniform_list`, use o handle da própria lista. No modo automático, mostre o indicador fino ao rolar.
- **Menu e flyout:** monte a camada fora do recorte da lista e impeça que o clique que a fecha chegue à linha abaixo.
