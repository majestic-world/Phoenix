# Visual do Phoenix

Cinza neutro, quase sem linhas: duas superfícies organizam a janela, e o preenchimento faz o trabalho que seria das bordas. Abra a [captura atual](phoenix.png). Patch Builder e Geodata Editor usam uma versão anterior deste visual; aproveite deles a composição, e daqui as cores, os cantos e os controles.

## Cores do tema Grafite

Defina os papéis uma vez, no tema do app. Em outros temas, preserve a relação entre eles.

| Papel | Cor | Onde |
| --- | --- | --- |
| Navegação | `#1F1F1F` | Barra lateral, do topo ao rodapé da janela, inclusive sob o título. |
| Conteúdo | `#191919` | Todo o resto: título, centro, painéis da direita e faixa de ícones. Uma só cor, sem moldura entre painéis. |
| Elevado | `#303030` | Campos, menus, listas de ação e caixas de texto. Hover de abas e de ações sem fundo. |
| Selecionado | `#404040` | Aba, linha ou segmento atual; hover dentro de superfície elevada; campo em edição. |
| Foco por teclado | `#4A4A4A` | Fundo do controle com foco. |
| Separador | `#292929` no conteúdo, `#282828` na navegação | Linha de 1 px entre regiões ou grupos. |
| Texto | `#EFEFEF` / `#B0B0B0` / `#8C8C8C` | Principal / secundário / discreto ou indisponível. |
| Ação principal | `#D9D9D9`, hover `#F2F2F2`, texto `#191919` | No máximo uma por contexto. |
| Estado | `#82D99F` / `#DED47E` / `#F29D79` | Sucesso ou adição / aviso ou alteração / erro ou remoção. |
| Informação | `#80BBFF` / `#B38CFF` | Renomeação / conflito. |

Cor viva aparece só na marca, nos ícones de arquivo e no estado.

## Janela

- **Título:** 40 px, integrado. Marca e contexto sobre a navegação; minimizar, maximizar e fechar à direita, sobre o conteúdo.
- **Navegação:** ações globais no topo, grupos com rótulo discreto no meio, preferências fixas no rodapé. Linhas de cerca de 30 px com ícone, nome e metadado alinhado à direita. A linha atual muda só o fundo.
- **Centro:** sem painel em volta. As abas têm 32 px, e a ativa se distingue pelo fundo. As ações locais são ícones soltos à direita.
- **Painéis da direita:** abertos por uma faixa de ícones sempre visível; o ícone ativo tem fundo selecionado. Uma linha fina separa painel e centro.
- **Rodapé:** na cor do conteúdo, só texto e ícones discretos.
- **Estado vazio:** marca pequena, pergunta de 26 px com peso médio e uma linha de apoio. Abaixo, uma lista de até 560 px em superfície elevada com canto de 16 px. Cada ação ocupa 44 px: ícone, nome, detalhe discreto e atalho em texto simples à direita, sem caixa em volta da tecla.

## Controles

| Controle | Medida e aparência |
| --- | --- |
| Campo | Mínimo de 36 px, canto de 10 px, fundo elevado. Em edição, fundo selecionado. |
| Botão de diálogo | 34 px, canto de 8 px, texto de 13 px com peso médio. Principal preenchido; secundário sem fundo até o hover. |
| Botão de ícone | 28 px, canto de 6 px, ícone de 14–16 px. Sem fundo até o hover. |
| Segmentos | Um fundo comum discreto com canto de 8 px; a opção atual tem fundo selecionado. |
| Interruptor | Trilho preenchido de 36 × 20 px e disco de 16 px. Desligado, trilho com 22% da cor do texto; ligado, cor de destaque. |
| Opção exclusiva ou caixa de seleção | Indicador preenchido de 16 px: 22% da cor do texto quando desmarcado, cor de destaque com símbolo quando marcado. |
| Diálogo | Cor do conteúdo sobre véu escuro, canto de 16 px e sombra. Campos elevados, botões à direita. |
| Ajuste | Rótulo e descrição à esquerda, controle à direita. Linha fina só entre itens. |

Interface em 13–14 px, título de seção em 14–16 px semibold. Espaço de 4–8 px entre controles relacionados e 16–24 px entre grupos. Ícones de traço uniforme, na cor do texto.
