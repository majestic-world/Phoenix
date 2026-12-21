# Verificação na janela real

Execute as verificações do projeto e abra a tela alterada com dados representativos. Compare capturas da mesma tarefa no tamanho habitual e no mínimo suportado. Se houver suporte, alterne tema, escala de texto e DPI, por exemplo 100% e 150%. Teste também após reabrir a janela.

## Hierarquia e conteúdo

- Coloque a captura do app ao lado do PNG local escolhido no início. Confira se o alinhamento, a proporção entre áreas e a ordem de leitura ajudam na tarefa. Preserve as diferenças que atendem ao produto e as cinco regras da skill.
- Identifique o destino atual, a informação decisiva e a ação principal sem passar o mouse. Confira se contraste, alinhamento e intervalos guiam essa leitura. Remova competição de cor em comandos secundários.
- Teste dados longos, vazios, carregando, filtrados e com erro. Confira truncamento, acesso ao valor completo, ações alcançáveis e ausência de sobreposições. Verifique se o layout estreito preserva o contexto e permite voltar.
- Confira a família resolvida e o tamanho efetivo no tema e nos componentes internos, inclusive dicas, placeholders, cabeçalhos, atalhos, menus e mensagens de erro. Procure fallback inesperado de Inter e valores menores que 13 px lógicos após escala.

## Controles e teclado

1. Inspecione inputs e botões primeiro. Percorra também os demais controles, inclusive os internos de busca, menus e diálogos. Observe repouso, hover, pressionado, foco por Tab e Shift+Tab, seleção, erro e indisponível. Reprove qualquer borda, outline, anel, sombra em volta ou contorno que reapareça por um quadro, inclusive após a troca de tema.
2. Deixe o ponteiro parado **sobre** um botão e chegue a ele por Tab. Compare com hover sozinho. Repita no campo vazio, preenchido e inválido e na linha selecionada. Mova o ponteiro para fora e de volta sem clicar. O foco deve continuar inequívoco sem anel, com seleção e erro ainda identificáveis. Confira o cursor de inserção. Compare as capturas do próprio app lado a lado.
3. Passe o mouse pelo texto, ícone, margem interna e áreas aninhadas de cada alvo habilitado. A mão deve cobrir todo o clique. Verifique edição de texto, divisão e arraste nas áreas correspondentes. Desabilitados ficam sem mão e sem ação.
4. Clique em cada campo de texto e depois numa área vazia, num texto estático e num botão sem relação. O cursor de inserção e o fundo de foco devem sumir. Clique de um campo direto em outro: só o segundo fica focado. Confira também após Enter e Escape.
5. Execute o fluxo principal uma vez com mouse e outra com teclado. Confirme uma só ativação, ordem de foco, nomes acessíveis, feedback e recuperação após falha. Teste Escape e retorno do foco ao fechar camadas. Confirme que uma ação interna não aciona o elemento atrás.

## Rolagem por região

- Abra com excesso antes de mover o ponteiro. Confira trilho e indicador em repouso, sem foco e após alguns segundos. Repita com excesso só em X, só em Y, em ambos e sem excesso nos eixos suportados.
- Use roda, teclado, clique no trilho e arraste até os extremos. Solte fora da região. Confira sincronismo, última linha e coluna acessíveis, canto livre e independência entre painéis. Verifique também com o ponteiro sobre a barra.
- Filtre ou redimensione até o conteúdo caber e depois exceder de novo. Confira desaparecimento e retorno imediatos por eixo sem deixar alvos invisíveis.

Registre o cenário observado e a correção feita. Diferencie inspeção estática, teste automatizado e interação na janela. Se o ambiente impedir execução ou captura, declare exatamente quais estados ou comportamentos ficaram pendentes.
