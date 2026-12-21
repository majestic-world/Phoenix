# Controles WinUI em GPUI

Medidas iniciais em pixels lógicos na escala padrão. Use alturas mínimas para conteúdo textual. Nas medidas de padding com quatro valores, a ordem é esquerda, topo, direita, base. Os nomes de cores seguem o [tema](theme.md).

## Navegação e documentos

- **NavigationView:** comece com painel aberto de 320 px e compacto de 48 px. No modo automático, experimente aberto a partir de 1008 px, compacto de 641 a 1007 px e recolhido com menu sobreposto abaixo disso. Ajuste à largura útil do conteúdo. No painel sobreposto, Escape ou clique externo fecha o menu e devolve o foco ao botão de abertura.
- **Destino lateral:** linha de 36 px com margens horizontais de 4 px e verticais de 2 px, caixa de ícone de 40 px e raio de 4 px. Em seleção, use fundo discreto de hover e uma barra de destaque de 3 × 16 px com pontas redondas, centralizada verticalmente à esquerda. Mantenha o marcador ao mover o ponteiro para outra linha. Em navegação horizontal, coloque-o abaixo do rótulo.
- **TabView:** altura mínima de 32 px, largura de 100–240 px, texto de 12 px, ícone de 16 px e alvo de fechar de 32 × 24 px. Use separadores curtos entre inativas. A ativa tem cantos superiores arredondados e nenhuma linha separando-a do documento. Mantenha a aba selecionada à vista ao abrir, fechar ou rolar. Não confunda aba de documento fechável com destino fixo de navegação.
- **Barra de comandos:** ações frequentes em botões discretos de 32 px, separadores só entre grupos e excesso em menu. Mantenha os comandos junto à região que modificam. O ícone de uma ação indisponível acompanha a cor do rótulo.

## Ações e entrada

- **Botão:** altura mínima de 32 px, raio de 4 px, borda de 1 px e padding inicial `11,5,11,6`. Centralize o texto pela linha de base. No neutro, reforce levemente a borda inferior no claro e a superior no escuro. Pressionado, use texto secundário e reduza o relevo sem mudar o tamanho. Reserve preenchimento de destaque para a ação principal do contexto.
- **TextBox e busca:** rótulo acima a 8 px, campo de 32 px ou mais, raio de 4 px, padding `10,5,6,6`. Borda fina com linha inferior mais escura ou clara que as laterais. Em edição, troque o fundo e desenhe uma linha inferior de destaque de 2 px **dentro** do campo. Use uma camada absoluta ou pintura sobreposta para que o texto não salte. Reserve área para limpar, revelar senha ou pesquisar apenas quando a ação existir.
- **ComboBox:** alinhe a altura com o campo, texto a 12 px da esquerda e chevron à direita. Abra uma lista com a largura do controle ou suficiente para os itens, limitada à janela. Mostre a seleção com marcador lateral; setas navegam, Enter confirma e Escape cancela.
- **CheckBox e RadioButton:** marca de 20 × 20 px dentro de linha de pelo menos 32 px. Clique no rótulo também altera o valor. Use quadrado arredondado com tique ou traço para seleção múltipla e círculo com ponto para alternativas exclusivas. Mantenha o grupo de rádio navegável por setas.
- **ToggleSwitch:** para efeito imediato, trilho de 40 × 20 px com raio de 10 px e indicador de 12 px. Desligado, use contorno forte e indicador à esquerda; ligado, trilho de destaque e indicador contrastante à direita. Se houver texto de estado, reserve a largura da maior variante para não deslocar o trilho.
- **Slider:** alvo de 32 px, trilho de 4 px, disco externo de 18 px e interno de 12 px. Pinte de destaque apenas o trecho até o valor e o centro do disco. Mostre o valor ou uma dica com a unidade quando a precisão importar.
- **Foco:** em botões e itens navegáveis, mostre anel externo contrastante de 2 px e separação interna de 1 px durante navegação por teclado, sem alterar o layout. Nos campos, preserve o indicador de edição. Não recorte o foco no limite de painéis roláveis. Foco móvel e seleção persistente são estados diferentes.

## Ajustes e listas

- **Ajuste:** comece com 16 px de padding horizontal e altura de 68 px para ícone, título e uma linha de descrição. Deixe o texto usar a largura livre e crescer em altura. Alinhe os controles da coluna direita pela borda externa. Se apenas o controle age, o restante da linha não deve parecer um botão.
- **Expander:** cabeçalho com mínimo de 48 px, chevron de 12 px em alvo de 32 px e corpo com padding de 16 px. Ao abrir, mantenha o contorno externo contínuo e uma divisão entre cabeçalho e corpo. Quando houver interruptor, o clique nele não deve disparar também a expansão.
- **Listas e tabelas:** alinhe números à direita e rótulos à esquerda. Em listas longas de altura fixa, use `uniform_list` e renderize só o intervalo solicitado. Não fixe a altura virtual se uma linha puder quebrar em várias. Preserve seleção por identidade ao ordenar ou filtrar.
- **Rolagem:** `overflow_y_scroll()` habilita o deslocamento, não desenha a barra. Compartilhe o mesmo handle persistente entre conteúdo e barra, um por região. Para `uniform_list`, use o handle da própria lista. Siga a preferência do sistema de sempre mostrar as barras; no modo automático, mostre indicador fino ao rolar e expanda ao aproximar o ponteiro. Reserve alvo de 12 px, indicador expandido de cerca de 6 px e comprimento mínimo de 30 px limitado ao trilho. Ao caber todo o conteúdo, remova o alvo. Confira roda, teclado, arraste e alcance dos dois extremos.

## Superfícies temporárias e retorno

- **Menu e flyout:** raio de 8 px, borda de 1 px e sombra suave. Itens com altura mínima de 32 px, margem `4,2,4,2` e hover de raio 4 px. Alinhe ícones, texto, atalhos e chevrons por coluna. No GPUI, monte a camada fora do recorte da lista, ancore-a ao acionador e inverta o lado quando faltar espaço. Feche sem permitir que o clique atravesse para a linha abaixo.
- **ContentDialog:** centralize sobre o véu modal. Use largura de 320–548 px limitada à área disponível, raio de 8 px, padding de 24 px, título de 20 px semibold e 12 px até a mensagem. Separe o rodapé por uma linha e distribua os botões com 8 px entre eles. Em pouca altura, role o corpo mantendo as ações acessíveis. Restrinja Tab ao diálogo, associe Escape ao cancelamento e restaure o foco ao fechar. A ação destrutiva não deve ser o padrão de Enter.
- **InfoBar:** para um resultado que não exige bloquear a tela, use faixa de pelo menos 48 px junto ao conteúdo afetado. Combine ícone de 16 px, título de 14 px semibold, mensagem de 14 px e ação corretiva quando disponível. Permita quebra de linha antes de ocultar informação.

Para controles fora desta lista, confira a [WinUI Gallery](https://github.com/microsoft/WinUI-Gallery) e os [recursos de cada controle](https://github.com/microsoft/microsoft-ui-xaml/tree/main/controls/dev). Traduza os papéis visuais e a interação para o componente GPUI do projeto.
