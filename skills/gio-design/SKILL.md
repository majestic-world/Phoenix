---
name: gio-design
description: Cria, ajusta e revisa interfaces desktop em Go e Gio (gioui.org) com composição e interação guiadas pela tarefa, identidade própria do produto e uso contido de cor. Use para decisões de layout, hierarquia, controles e comportamento de janelas Gio.
metadata:
  version: "1.0.0"
---

# Gio Design

Parta do que a pessoa precisa fazer. Se o pedido é implementar, entregue a interface funcional em Go e Gio. Se é revisar, relate problemas observáveis e correções. Em ajustes locais, preserve comandos, dados, atalhos e preferências existentes.

## Escolha pela tarefa

Leia o `go.mod`, o tema e os widgets do app. Identifique o conteúdo que merece mais espaço, a ação mais frequente e o que precisa ficar visível durante essa ação. Considere volume real de dados, tamanho da janela e uso de teclado. Dê prioridade às referências fornecidas pelo usuário e à identidade do produto.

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

Aplique também a widgets prontos de `widget/material` e `gioui.org/x`, componentes compostos, menus, diálogos e camadas flutuantes. As referências visuais não alteram estas regras.

1. **Inter** em todo o texto da interface. Embuta os arquivos dos pesos usados, carregue-os no `text.Shaper` do tema e defina `th.Face = "Inter"`. Reserve monoespaçada para conteúdo técnico que exige alinhamento, como código.
2. **Nenhum texto abaixo de 13 px lógicos** (`unit.Sp`), inclusive conteúdo técnico, dicas, atalhos, metadados, cabeçalhos, rodapés e texto desenhado à mão. `material.Caption`, `Overline`, `Body2` e `Subtitle2` derivam tamanhos menores de `th.TextSize`; confira o valor final. Aplique o mínimo depois da escala de texto. Amplie, quebre ou reorganize o conteúdo quando faltar espaço.
3. **Barras visíveis em repouso por eixo** desde o primeiro quadro com deslocamento possível. Trilho e indicador permanecem visíveis sem hover, foco ou atividade. Oculte só no eixo que cabe. Siga [Rolagem](references/scrollbars.md).
4. **Mão em todo alvo clicável habilitado** com `pointer.CursorPointer.Add(gtx.Ops)` dentro do widget passado a `Clickable.Layout`, no componente compartilhado e em toda a área de clique, inclusive ícones, abas, linhas, links, menus e cabeçalhos expansíveis. Os widgets de `material` não definem esse cursor. Mantenha a mão também em itens ativos, selecionados e pressionados. Desabilitados ficam inertes (`gtx.Disabled()`) e sem mão. Reserve os cursores de edição, arraste e redimensionamento às áreas dedicadas a essas operações.
5. **Zero contorno, borda, outline ou anel em qualquer controle, em todos os estados.** Não use `widget.Border`, `clip.Stroke` em volta de controles, ícones de caixa vazada, sombra do `material.Switch` nem campos com moldura de `gioui.org/x`. Nunca simule anel com sombra, traço ou camada externa. Mostre o foco de teclado com mudança inequívoca de preenchimento e contraste do conteúdo, perceptível mesmo com hover, seleção ou erro. `material.Button` e `material.Clickable` pintam hover e foco com a mesma camada; use um componente próprio. Preserve o cursor de inserção e explique erros com texto ou símbolo. Veja [Controles e foco](references/gio.md).

## Implemente e verifique

Consulte [Implementação em Gio](references/gio.md) ao trabalhar com layout, eventos, tipografia e estados. Use as APIs da versão do `go.mod`. **Todo campo de texto perde o foco quando o clique cai fora dele.** O Gio só troca o foco por `key.FocusCmd`: clicar numa área vazia ou num botão mantém o foco no `widget.Editor`. Registre na raiz da janela um handler de `pointer.Press` que executa `key.FocusCmd{}` antes de desenhar os widgets; veja [Foco e ativação](references/gio.md). Deixe cada painel justificar o espaço que ocupa. Ao estreitar, mantenha a ação principal e uma forma de retornar ao contexto anterior.

Execute as verificações do projeto (`go vet`, `go test` e o build do app) e siga o [roteiro na janela real](references/verification.md). Corrija problemas no componente ou tema responsável. Informe a referência que influenciou a decisão, o que adaptou ao produto, o que verificou de fato e o que ficou sem observação direta.
