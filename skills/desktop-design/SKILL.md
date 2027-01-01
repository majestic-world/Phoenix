---
name: desktop-design
description: Cria, ajusta e revisa interfaces desktop em Go e Gio (gioui.org) ou em Rust e GPUI, sem contorno em botões, campos e outros controles. Use para decisões de layout, hierarquia, controles e comportamento de janelas Gio ou GPUI, ou para aplicar o visual do Phoenix.
metadata:
  version: "1.0.0"
---

# Design de apps desktop em Gio e GPUI

Parta do que a pessoa precisa fazer. Se o pedido é implementar, entregue a interface funcional. Se é revisar, relate problemas observáveis e correções. Em ajustes locais, preserve comandos, dados, atalhos e preferências existentes.

## 1. Leia o projeto e o guia da biblioteca

Leia o manifesto, o tema e os componentes do app. **Antes de escrever código, leia inteiro o guia da biblioteca usada**: ele mostra onde ela desenha contornos por conta própria e como tirá-los.

| Manifesto | Guia |
| --- | --- |
| `go.mod` com `gioui.org` | [Gio](references/gio.md) |
| `Cargo.toml` com `gpui` ou um fork dele | [GPUI](references/gpui.md) |

Confirme as APIs na versão fixada no manifesto. Em projeto novo, siga a biblioteca ou linguagem pedida; se o pedido não indicar nenhuma, pergunte.

Defina também a identidade visual. Se o produto já tem uma, ela prevalece. Se o usuário pedir o visual do Phoenix, ou se o app for novo e sem identidade definida, aplique [Phoenix](references/phoenix.md).

## 2. Escolha a referência pela tarefa

Identifique o conteúdo que merece mais espaço, a ação mais frequente e o que precisa continuar visível durante ela. **Abra a imagem mais próxima da tarefa antes de desenhar.** Capturas enviadas pelo usuário têm prioridade.

| Tarefa | Referência | O que aproveitar |
| --- | --- | --- |
| Alternar entre projetos, sessões e documentos | [Phoenix](references/phoenix.png) | Navegação em uma superfície e todo o resto em outra. Centro livre para o trabalho, painéis auxiliares à direita, seleção só pelo fundo. |
| Conferir muitos itens antes de agir | [Patch Builder](references/patch-builder.png) | Tabela flexível com cabeçalho fixo, resumo lateral com cerca de ¼ da largura, consequência da operação em destaque. |
| Manipular uma superfície e editar a seleção | [Geodata Editor](references/geodata-editor.png) | Área de trabalho dominante, inspetor ajustável com seções recolhíveis, contexto da seleção no rodapé. |
| Escrever e ler | [Bear](references/bear.png) | Maior área contínua para o documento; título, espaço e largura de linha guiam a leitura. |
| Navegar e comparar | [Linear](references/linear.png) | Destino, lista e detalhe distinguidos por alinhamento, peso e contraste. |
| Buscar e confirmar | [Raycast](references/raycast.png) | Digitação fica na busca, setas movem a seleção, a prévia acompanha e a ação do Enter está à vista. |

Use uma referência para a composição e outras só para a interação que faltar. Aproveite proporção, alinhamento e hierarquia, não marcas nem textos. **Algumas capturas mostram controles com contorno ou sombra, como caixas de seleção, campos numéricos e botões. Não copie isso: a regra abaixo prevalece sobre qualquer imagem.** [Origem das imagens](references/sources.md).

## 3. Zero contorno em controles

**Nenhum botão, campo, seletor, caixa de seleção, aba, linha ou item de menu tem borda, outline, anel ou traço em volta, em nenhum estado:** repouso, hover, pressionado, foco, selecionado, erro ou indisponível.

- **Não adicione.** Também não simule com sombra, camada externa maior, linha inferior ou borda transparente que ganha cor no foco.
- **Remova o que é nativo.** Se a biblioteca ou o componente desenha o contorno, desligue-o no tema ou no componente compartilhado. Se não houver como desligar, faça um componente próprio. Trocar a cor do contorno não conta como remover.
- **Mostre o estado pelo preenchimento.** O controle se separa do fundo por uma superfície mais clara ou mais escura. Hover, seleção e foco têm, cada um, um preenchimento próprio.
- **Foco por teclado continua visível**, pelo fundo e, se preciso, pela cor do conteúdo. Ele precisa se distinguir do hover mesmo com o ponteiro parado sobre o controle. No campo, o fundo muda e o cursor de inserção aparece.
- **Erro** é mensagem junto ao campo, com símbolo e cor. O campo não ganha moldura.
- **Linha só separa regiões**, como navegação e conteúdo, ou grupos de uma lista. Ela ocupa um lado e nunca fecha o perímetro de um controle.

Ao ajustar uma tela que já tem contornos em controles, remova-os nos controles que a tarefa toca e avise sobre os demais.

## 4. Regras para toda a interface

Valem também para componentes prontos, menus, diálogos e camadas flutuantes.

- **Composição:** defina a hierarquia por tamanho, peso, alinhamento, luminosidade e espaço; use cor para ação e estado. Cada painel precisa servir a uma tarefa: omita cartões, barras e áreas vazias. Ao estreitar, encurte metadados e recolha áreas auxiliares antes de comprimir o conteúdo, e mantenha a ação principal e o caminho de volta.
- **Texto:** Inter em toda a interface, com os pesos usados empacotados no app; monoespaçada só para código, caminhos, hashes e valores que precisam alinhar. Nenhum texto fica abaixo de 13 px lógicos depois da escala, inclusive dicas, atalhos e rodapés. Se faltar espaço, encurte, quebre ou reorganize. Texto truncado dá acesso ao valor completo.
- **Cursor:** mão em toda a área de todo alvo clicável habilitado, inclusive ícones, abas, linhas e cabeçalhos expansíveis. Cursor de texto na edição e de redimensionamento nos divisores. Indisponível fica inerte e sem mão. Defina isso no componente, não em cada chamada.
- **Rolagem:** se o conteúdo excede a área em um eixo, trilho e indicador desse eixo ficam visíveis em repouso, desde o primeiro quadro. Se cabe, não há barra nem alvo invisível. Para desenhar a barra, siga [Rolagem](references/scrollbars.md).
- **Foco em campos:** todo campo de texto perde o foco quando o clique cai fora dele, e Escape encerra a edição. Enter também encerra em campo de uma linha. Nenhuma das duas bibliotecas faz isso sozinha.
- **Teclado:** botão, menu e atalho usam o mesmo comando e a mesma condição de disponibilidade. Controles próprios têm papel, nome acessível e ativação por teclado. Fechar uma camada com Escape devolve o foco à origem.
- **Estado:** foco, seleção, rolagem e rascunho sobrevivem entre quadros, ligados à identidade do item e não ao índice. Resultado assíncrono antigo não substitui a tela atual. Diferencie carregando, vazio, filtro sem resultado e erro, cada um com a ação pertinente.

## 5. Verifique na janela real

Execute as verificações do projeto e abra o app com dados representativos, no tamanho habitual e no mínimo suportado.

1. **Procure contornos no código** da interface alterada com a busca indicada no guia da biblioteca. Cada resultado deve ser separador de região; remova os demais.
2. **Procure contornos na janela.** Em cada campo e botão, confira repouso, hover, pressionado, foco por Tab, erro e indisponível. Repita após trocar de tema, que pode restaurar os padrões da biblioteca.
3. Com o ponteiro parado sobre um botão, chegue a ele por Tab: o foco deve aparecer pelo preenchimento.
4. Clique em cada campo e depois numa área vazia, num texto e num botão: cursor de inserção e fundo de foco somem. Clique de um campo direto em outro: só o segundo fica focado.
5. Confira fonte e tamanho mínimo, mão em toda a área clicável, textos longos, vazio e erro.
6. Em cada região que rola, confira a barra antes de mover o ponteiro, o alcance dos extremos por roda e arraste, e o sumiço quando o conteúdo passa a caber.
7. Execute a ação principal uma vez com mouse e outra com teclado.

Informe a referência usada, os contornos nativos removidos, o que verificou na janela e o que não pôde observar.
