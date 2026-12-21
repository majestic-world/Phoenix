---
name: gpui-win-ui-like
description: Cria e ajusta interfaces desktop em Rust e GPUI com a aparência do WinUI 3 no Windows 11, em temas claro e escuro.
disable-model-invocation: true
metadata:
  version: "1.1.0"
---

# GPUI com aparência de WinUI 3

Use por pedido explícito de `/gpui-win-ui-like` ou `$gpui-win-ui-like`. Implemente a interface funcional em Rust e GPUI. WinUI 3 é a referência visual e de interação, não uma troca de framework. Ao ajustar uma tela, preserve comandos, atalhos, dados e preferências do app.

## 1. Escolha uma janela de referência

Leia o manifesto, o tema e os componentes do projeto de destino. Identifique a tarefa principal e o que precisa permanecer visível durante a ação. **Abra a imagem local mais próxima antes de desenhar.** Se o usuário forneceu uma captura, ela tem prioridade. Use a Gallery como referência de controles; os demais apps mostram composições do Windows, não necessariamente a mesma tecnologia.

| Tarefa | Referência | O que reproduzir |
| --- | --- | --- |
| Navegar entre páginas | [WinUI 3 Gallery — ajustes](references/gallery-settings.png) | Barra de título com busca, navegação sobre a base, página contínua com canto superior esquerdo arredondado. Item atual com marcador vertical, inclusive sem hover. |
| Explorar um catálogo | [WinUI 3 Gallery — início](references/gallery-home.png) | Destaques horizontais acima de uma coleção que muda o número de colunas. Reserve a área ilustrada para conteúdo editorial real. |
| Ajustar preferências | [Configurações do Windows](references/windows-settings.png) | Caminho e título na mesma linha. Ícone, rótulo e descrição à esquerda; controle à direita. Separe expansão de ativação. |
| Conferir uma operação em lote | [PowerRename](references/power-rename.png) | Opções e ação principal na lateral; seleção, original e resultado alinhados em uma prévia flexível. |
| Inspecionar uma seleção | [Registry Preview](references/registry-preview.png) | Barra de comandos comum, documento de um lado, árvore e detalhes sincronizados do outro. |
| Editar um documento | [Bloco de Notas](references/notepad.png) | Título, menu curto, área de edição dominante e status discreto. |
| Trabalhar com abas e menus | [Explorador de Arquivos](references/explorer-menu.png) | Aba ativa conectada ao conteúdo, comandos abaixo dela e menu flutuante ancorado no ponto de interação. |
| Executar um comando rápido | [Advanced Paste](references/advanced-paste.png) | Campo em foco acima de uma lista curta, ícones alinhados e atalhos à direita. |
| Concentrar a tela em uma ação | Relógio [claro](references/clock-light.png) e [escuro](references/clock-dark.png) | Navegação compacta, valor dominante e ações agrupadas abaixo. Compare o contraste do mesmo comando nos dois temas. |

Use só as regiões que a tarefa exige. As imagens têm escalas diferentes: compare proporções e alinhamentos, não converta pixels da captura diretamente em medidas de layout. [Origem e licença das imagens](references/sources.md).

## 2. Construa a janela de fora para dentro

1. **Tema.** Aplique a [paleta por camada e estado](references/theme.md) no tema compartilhado. Abra a prancha de controles do tema alvo: [claro](references/controls-light.png) ou [escuro](references/controls-dark.png). Use a preferência explícita do app ou, em modo automático, a aparência da janela. Atualize também menus e diálogos ao trocar de tema.
2. **Base.** No Windows compatível, use `WindowBackgroundAppearance::MicaBackdrop` para janelas comuns e `MicaAltBackdrop` para uma faixa de abas integrada. Deixe a base aparecer pelo título e pela navegação. No backend `gpui-pre-windows` 0.3.15, o caminho via DWM exige build 22621 ou posterior. Se faltar suporte ou o efeito estiver desativado, pinte a base sólida. Transparência pura deixa ver outras janelas e não substitui Mica.
3. **Título.** Preserve a moldura nativa se não houver conteúdo integrado. Para título próprio no Windows, use `TitlebarOptions` com `appears_transparent: true`. Comece com 32 px de altura ou 48 px com busca. Marque apenas o espaço livre com `WindowControlArea::Drag`; reserve 46 px de largura por botão com `Min`, `Max` e `Close`. Alterne o glifo de maximizar/restaurar e use vermelho com glifo branco no hover de fechar. Preserve o hit test do sistema, sem disparar o mesmo comando duas vezes.
4. **Corpo.** Use `div().size_full().flex().flex_col()` na raiz, `flex_none()` nas barras fixas e `flex_1().min_w_0().min_h_0()` em cada ancestral flexível do conteúdo rolável. Com navegação lateral, coloque a página sobre a base com borda de 1 px no topo e à esquerda e raio de 8 px só no encontro dessas bordas. Em uma página de ajustes, comece com 32–36 px de margem, 24–32 px entre grupos, 8 px entre título e grupo e 4 px entre linhas. Em um editor, entregue esse espaço ao documento.
5. **Escala.** Trabalhe em `px()` lógicos; o GPUI aplica o DPI. Use grade de 4 px e ajuste óptico de 1 px quando necessário. Ao estreitar, recolha a navegação, mova comandos secundários para o menu de excesso e empilhe controles sob rótulos longos antes que colidam. Preserve a ação principal.

## 3. Faça os controles parecerem e responderem como os do Windows

- **Tipografia:** no Windows, use a família Segoe UI Variable disponível no sistema, com Segoe UI como alternativa. Defina a família na raiz e no tema dos componentes. Comece com tamanho/entrelinha de 14/20 para corpo e comandos, 12/16 para legenda e metadados, 14/20 semibold para seções, 20/28 semibold para subtítulos e 28/36 semibold para título de página. Reserve monoespaçada para conteúdo técnico. Respeite a escala de texto e deixe a altura crescer com ela.
- **Ícones:** use Segoe Fluent Icons quando disponível, ou SVG Fluent equivalente. Centralize glifos de 16 px em comandos e de 20 px em linhas de ajustes. Use a cor do texto, com nome acessível e dica para botões sem rótulo. Preserve o cursor padrão em botões, mão em links e cursor de texto na edição.
- **Componentes:** consulte as [medidas e interações por controle](references/controls.md) para cada família que a tela usa. Estilize os componentes existentes antes de desenhar novos. Preserve edição, seleção de texto, IME, navegação por teclado e semântica acessível.
- **Estado:** mantenha foco, seleção, expansão e rolagem na entidade da view, com IDs estáveis por item. Compartilhe ações entre menu, botão e atalho. **Todo campo de texto perde o foco ao clicar fora dele:** o GPUI não faz isso sozinho, então envolva o campo num contêiner com `.on_mouse_down_out(...)` que chama `window.blur()` se o `FocusHandle` do campo estiver focado (ou foca a raiz da view quando houver atalhos de janela), e faça Enter e Escape encerrarem a edição do mesmo modo. Sem isso o marcador de foco e o cursor ficam presos até outro campo ser clicado. Separe selecionado, hover, pressionado, foco por teclado e indisponível. Faça transições curtas apenas no elemento que mudou; com movimento reduzido, mostre o estado final diretamente.

## 4. Compare com a referência

Execute as verificações do projeto e abra o app real. Capture a mesma tarefa na largura normal e na mínima suportada. Compare primeiro a divisão da janela, depois linhas de base, altura dos controles, cantos, bordas e contraste. Corrija diferenças no componente ou token compartilhado, não com deslocamentos por instância.

- Nos temas suportados, confira a janela ativa e inativa, conteúdo vazio e preenchido, rótulos longos e escala de 100% e 150% quando disponível. Em alto contraste, compare a separação dos controles com a [Calculadora](references/calculator-contrast.png).
- Clique em cada campo de texto e depois numa área vazia: o marcador de foco e o cursor de inserção devem sumir.
- Execute a ação principal com mouse e teclado. Confirme foco visível, seleção persistente ao sair com o ponteiro, controles indisponíveis inertes, retorno do foco ao fechar camadas e acesso ao último item rolável.
- Se alterou o título, teste arraste, duplo clique, maximizar/restaurar, Snap Layouts quando disponível e fechamento com a confirmação do app. Verifique que clicar na busca ou nas abas não arrasta a janela.

Informe a referência usada, o que observou na janela e o que ficou sem verificação. Diferencie efeitos nativos de aproximações em GPUI.
