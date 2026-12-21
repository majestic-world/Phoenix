---
name: gpui-design
description: Cria, ajusta e revisa interfaces desktop em Rust e GPUI com composição e interação guiadas pela tarefa, identidade própria do produto e uso contido de cor. Use para decisões de layout, hierarquia, controles e comportamento de janelas GPUI.
metadata:
  version: "1.1.0"
---

# GPUI Design

Parta do que a pessoa precisa fazer. Se o pedido é implementar, entregue a interface funcional em Rust e GPUI. Se é revisar, relate problemas observáveis e correções. Em ajustes locais, preserve comandos, dados, atalhos e preferências existentes.

## Escolha pela tarefa

Leia o manifesto, o tema e os componentes do app. Identifique o conteúdo que merece mais espaço, a ação mais frequente e o que precisa ficar visível durante essa ação. Considere volume real de dados, tamanho da janela e uso de teclado. Dê prioridade às referências fornecidas pelo usuário e à identidade do produto.

**Antes de desenhar ou alterar a interface, abra e inspecione os PNGs locais mais relevantes para a tarefa.** Use a tabela para escolher a referência principal. Abra outra quando ela ajudar a decidir uma parte diferente do fluxo. Resolva os caminhos a partir da pasta desta skill. Consulte o [catálogo](references/gallery.md) para interpretar as imagens e identifique o que aproveitar e o que dispensar no produto.

| Tarefa | O que observar |
| --- | --- |
| Escrever e ler | [Bear](references/bear.png) — espaço reservado ao editor e peso relativo da navegação. |
| Navegar e comparar | [Linear](references/linear.png) — hierarquia entre navegação, lista e detalhe selecionado. |
| Buscar e confirmar | [Raycast](references/raycast.png) — relação entre consulta, resultados, prévia e comando de abertura. |
| Projetar uma IDE com terminais, projetos e Git | Siga o [caso de projeto de uma IDE](references/ide.md) para decidir o que persiste entre sessões e quais áreas podem sair da tela. |

Use somente essas três referências externas. Se um PNG faltar ou não abrir, procure a mesma captura nas [fontes oficiais](references/sources.md). Se não conseguir vê-la, informe a limitação e trabalhe com o fluxo e a interface real do produto. Não gere imagens, recriações ou mockups para completar a seleção.

Busque uma aparência moderna, sóbria e profissional. Defina a hierarquia primeiro por tamanho, peso, alinhamento, contraste de luminosidade e espaço. Ajuste o ritmo à tarefa. Aproxime dados comparáveis, separe grupos e dê espaço a leitura e manipulação. Use cor com parcimônia para orientar a ação ou comunicar estado. Verifique se a hierarquia e o significado sobrevivem em tons de cinza. Escolha paleta, densidade, cantos e estrutura conforme o produto. Evite criar painéis, cartões ou barras sem função no fluxo.

## Cinco regras em toda a interface

Aplique também a controles prontos, componentes compostos, menus, diálogos e camadas flutuantes. As referências visuais não alteram estas regras.

1. **Inter** em todo o texto da interface. Registre a fonte e os pesos usados e defina a família na raiz e no tema. Reserve monoespaçada para conteúdo técnico que exige alinhamento, como código.
2. **Nenhum texto abaixo de 13 px lógicos**, inclusive conteúdo técnico, dicas, atalhos, metadados, cabeçalhos, rodapés e texto desenhado à mão. Aplique o mínimo depois da escala de texto. Amplie, quebre ou reorganize o conteúdo quando faltar espaço.
3. **Barras visíveis em repouso por eixo** desde o primeiro quadro com deslocamento possível. Trilho e indicador permanecem visíveis sem hover, foco ou atividade. Oculte só no eixo que cabe. Siga [Rolagem](references/scrollbars.md).
4. **Mão em todo alvo clicável habilitado** com `.cursor_pointer()` no componente compartilhado e em toda a área de clique, inclusive ícones, abas, linhas, links, menus e cabeçalhos expansíveis. Mantenha a mão também em itens ativos, selecionados e pressionados. Desabilitados ficam inertes e sem mão. Reserve os cursores de edição, arraste e redimensionamento às áreas dedicadas a essas operações.
5. **Zero contorno, borda, outline ou anel em qualquer controle, em todos os estados.** Remova também os padrões do tema, biblioteca, componente interno e contêiner, sobretudo em inputs e botões. Nunca simule anel com sombra, traço ou camada externa. Mostre o foco de teclado com mudança inequívoca de preenchimento e contraste do conteúdo, perceptível mesmo com hover, seleção ou erro. Preserve o cursor de inserção e explique erros com texto ou símbolo. Veja [Controles e foco](references/gpui.md).

## Implemente e verifique

Consulte [Implementação em GPUI](references/gpui.md) ao trabalhar com layout, ações, tipografia e estados. Use as APIs da versão do projeto. **Todo campo de texto perde o foco quando o clique cai fora dele** (`on_mouse_down_out` com `window.blur()`); veja [Foco e ativação](references/gpui.md). Deixe cada painel justificar o espaço que ocupa. Ao estreitar, mantenha a ação principal e uma forma de retornar ao contexto anterior.

Execute as verificações do projeto e siga o [roteiro na janela real](references/verification.md). Corrija problemas no componente ou tema responsável. Informe a referência que influenciou a decisão, o que adaptou ao produto, o que verificou de fato e o que ficou sem observação direta.
