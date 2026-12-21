---
name: phoenix-gpui-design
description: Aplica o estilo visual do Phoenix, Patch Builder e Geodata Editor a apps desktop em Rust e GPUI, com barras de rolagem sempre visíveis.
disable-model-invocation: true
metadata:
  version: "1.4.0"
---

# Phoenix GPUI Design

Use somente quando o usuário pedir explicitamente `/phoenix-gpui-design` ou `$phoenix-gpui-design`. A skill orienta o design da tarefa pedida. Se o pedido for criar um app, entregue a interface funcional em Rust e GPUI; se for ajustar uma tela, preserve os fluxos e atalhos existentes.

## 1. Escolha a composição pela tarefa

Leia o manifesto e a UI do projeto de destino. Identifique o conteúdo que precisa de mais espaço, a ação mais frequente e o que o usuário precisa consultar ou alterar sem perder o contexto. Abra a imagem local da composição mais próxima **antes de desenhar**. Use as proporções, a densidade e os estados dos controles, não os nomes, marcas ou funções dos exemplos.

| Quando o usuário precisa… | Referência visual | Composição |
| --- | --- | --- |
| Alternar entre documentos ou sessões | [Phoenix — área central](references/workspace.png) | Abas e ferramentas locais acima do documento. Se houver hierarquia, árvore à esquerda; se houver consultas simultâneas, painel divisível à direita. Sem documento, centralize uma lista curta de ações reais com atalhos à direita. |
| Conferir muitos itens antes de executar uma ação | [Patch Builder — comparação](references/comparison.png) | Entradas alinhadas acima de uma única superfície. Tabela flexível com cabeçalho fixo, resumo lateral com cerca de ¼ da largura e totais alinhados no rodapé. Destaque a consequência da operação. |
| Manipular uma superfície e editar a seleção | [Geodata Editor — inspetor](references/inspector.png) | Área de trabalho dominante, ferramentas junto à borda superior, divisor arrastável e inspetor de largura ajustável. Abas por finalidade, seções recolhíveis e campos alinhados. Contexto da seleção no rodapé. |

Para um fluxo simples, use apenas a superfície central e seus comandos. Cada painel adicional precisa resolver uma tarefa simultânea. Exemplo: num editor de texto, dê o espaço ao documento, mostre a árvore quando houver pasta aberta e use o rodapé para linha, coluna e codificação. Não reserve um inspetor vazio.

## 2. Aplique o grafite

Reutilize o tema e os componentes existentes. Se faltarem, defina uma paleta semântica única e componha os controles a partir dela. Use estes valores iniciais para o tema escuro; em outros temas, preserve a hierarquia e o contraste entre papéis.

| Papel | Cor | Aplicação |
| --- | --- | --- |
| Moldura | `#2A2A2A` | Janela, barra de título e respiros entre painéis. Pontilhado discreto opcional só na moldura exposta. |
| Superfície de trabalho | `#171717` | Documento, lista, tabela e interior dos campos. É a região mais funda. |
| Superfície elevada | `#222222` | Barras locais, cabeçalhos, inspetor, menus e grupos de ações. |
| Linha e hover | `#333333` | Separadores de 1 px e fundo de controle sob o ponteiro. |
| Seleção | `#434343` | Aba, linha ou segmento ativo. Diferencie o foco de teclado sem contorno (veja **Sem outline**). |
| Texto | `#E6E6E6` / `#B3B3B3` / `#939393` | Conteúdo, informação secundária e estado desabilitado. |
| Ação primária | `#D9D9D9` → `#EEEEEE` no hover | Texto e ícone `#171717`. No máximo uma ação preenchida por contexto, como Salvar ou Gerar. |
| Destaque e estado | `#F4CD88` / `#82D99F` / `#FF8C80` | Dourado para marca, valor importante ou alteração; verde para sucesso; coral para erro ou remoção. Combine cor com texto ou símbolo. |

- **Tipo:** use sempre a fonte Inter em todo texto da interface (rótulos, botões, campos, abas, menus, tabelas, metadados, dicas e títulos); registre-a como fonte padrão da janela, não em cada elemento. **Nenhum texto tem menos de 13 px**, nem metadados, rodapé, cabeçalhos de tabela, badges ou dicas. Use 13–14 px para a interface e metadados e 14–16 px semibold para títulos de seção. Reserve 24–28 px para o título de um estado vazio. JetBrains Mono, também com mínimo de 13 px, só para código, caminhos, hashes, coordenadas e valores que precisam se alinhar. Respeite as fontes e a escala configuradas pelo usuário, sem descer do mínimo de 13 px ao reduzir a escala. Se faltar espaço, encurte o texto ou troque-o por ícone com dica, em vez de reduzir a fonte.
- **Ritmo:** use `px()` lógicos. Intervalos de 4–8 px entre controles relacionados, 8–12 px entre regiões e 16–24 px na margem de um fluxo mais espaçoso. Linhas e controles com 28–34 px de altura. Raios de 4–6 px nos controles e 8–12 px no contorno dos painéis. Dentro deles, separe seções por linhas, não por cartões aninhados.
- **Sem outline:** nunca desenhe contorno, anel de foco nem borda colorida em campos, botões, abas, linhas ou menus, em nenhum estado (repouso, hover, pressionado, foco, erro). Não use `.border_*`, `.outline` nem `.shadow` de anel para sinalizar estado. Campos e botões ficam sem borda; o campo se distingue pelo fundo `#171717` sobre a superfície elevada. Sinalize foco e estado com troca de fundo (`#333333` hover, `#434343` selecionado ou focado), cor do texto/ícone, cursor de texto visível e, para erro, texto ou símbolo coral. Só separadores de 1 px entre regiões são permitidos como linha.
- **Cursor de mão:** todo elemento clicável (botões, botões de ícone, abas, itens de menu, linhas e itens de lista selecionáveis, cabeçalhos recolhíveis, links) usa `.cursor_pointer()` em repouso e em todos os estados, exceto indisponível, que usa `.cursor_default()` (ou `.cursor_not_allowed()` se o app já adota). Campos de texto usam `.cursor_text()`, divisores arrastáveis o cursor de redimensionamento (`.cursor_col_resize()` ou `.cursor_row_resize()`) e a região de arraste da janela mantém o cursor padrão. Aplique o cursor no componente do botão, não em cada chamada, para que nenhum botão fique sem ele.
- **Ícones:** SVG de traço uniforme, 14–18 px, centralizado em uma área clicável do tamanho do controle. Use a cor do texto. Botões de ícone têm nome acessível e dica com o atalho real. Use rótulos curtos no idioma do app.

## 3. Monte a janela em GPUI

1. Componha a raiz com `div().size_full().flex().flex_col()`. Reserve `flex_none()` para título, ferramentas fixas e rodapé. No miolo, use `flex_1().min_h_0().min_w_0()` e propague o mínimo zero pelos ancestrais flexíveis até a área que deve encolher.
2. Na barra de título integrada, alinhe marca, nome e contexto à esquerda; ações globais e controles da janela à direita. Use cerca de 40 px para uma legenda simples ou 54–58 px com comandos. Preserve arraste, duplo clique e controles nativos; mantenha botões fora da região de arraste. Ações locais ficam junto ao conteúdo que afetam.
3. Dê ao centro o espaço restante. Ao estreitar a janela, encurte metadados, troque rótulos secundários por ícones com dica e recolha áreas auxiliares antes de comprimir o conteúdo principal. Trunque caminhos longos com acesso ao valor completo. Mantenha o comando principal alcançável.
4. Use IDs estáveis e mantenha foco, seleção, divisores e posição de rolagem na entidade da view. Compartilhe a mesma ação entre botão, menu e atalho. **Todo campo de texto perde o foco quando o clique cai fora dele:** o GPUI não faz isso sozinho, então envolva o campo (com prefixos, botões internos e popups) num contêiner com `.on_mouse_down_out(...)` que chama `window.blur()` se o `FocusHandle` do campo estiver focado (ou foca a raiz da view quando houver atalhos de janela). Enter e Escape também encerram a edição. Centralize isso no componente de campo do app. Separe hover, pressionado, selecionado, foco e indisponível, sem usar outline (veja **Sem outline**). Para listas grandes de altura fixa, use `uniform_list` e renderize só o intervalo solicitado.
5. **Toda região que rola deve mostrar a barra em repouso, desde o primeiro quadro com excesso de conteúdo.** Para cada eixo, siga [Rolagem em GPUI](references/scrollbars.md), inclusive em abas, campos multilinha, menus, diálogos e listas virtuais. A roda funcionar não comprova que a barra está visível.

## 4. Verifique a interface real

Execute as verificações do projeto e abra o app. Compare a janela com a referência escolhida, em tamanho normal e na menor largura suportada. Confira alinhamento, contraste, foco por teclado (visível sem contorno), ausência de bordas ou anéis em campos e botões, cursor de mão em todo elemento clicável, perda de foco de cada campo de texto ao clicar fora (cursor de inserção e fundo de foco somem), fonte Inter e tamanho mínimo de 13 px em todo texto, textos longos, estado vazio e conteúdo preenchido. Execute a ação principal e confira o retorno visual. Aplique a verificação de rolagem em cada região afetada. Corrija recortes e sobreposições antes de concluir. Informe o que verificou e o que não pôde observar diretamente.
