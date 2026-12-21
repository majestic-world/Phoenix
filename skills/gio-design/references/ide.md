# Projetar uma IDE a partir do trabalho

Comece por um percurso real. A pessoa abre um projeto, inicia um servidor, roda testes em outra sessão, corrige um arquivo e confere o que mudou no Git. Desenhe primeiro a menor janela que permite fazer isso sem perder o processo em execução, o local da edição ou a seleção de revisão.

## Aplique as três referências ao fluxo

Use o [catálogo de apps reais](gallery.md) para estudar as relações entre os elementos. As soluções para terminais e Git abaixo são propostas para a IDE.

| Referência | Decisão de projeto | Como saber se funciona |
| --- | --- | --- |
| Raycast · busca e prévia | Ofereça uma busca de sessões por nome, projeto e diretório. Ao percorrer resultados, mostre a última saída sem enviar teclas ao shell. Só transfira o foco ao confirmar. | A pessoa distingue dois terminais do mesmo perfil e pode cancelar sem sair da sessão original. |
| Bear · espaço de leitura | Entregue a maior área contínua ao conteúdo em uso, seja código, saída de testes ou diff. Quando a pessoa localizar a falha, permita recolher a saída e recuperar a largura da edição. | O trecho relevante continua visível ao voltar e o editor recupera a posição do cursor. |
| Linear · hierarquia e escopo | Separe o projeto ativo das ações sobre a sessão ou o arquivo. Na revisão, agrupe os caminhos por estado e diferencie a linha em foco das alterações incluídas no commit. | Antes de executar a ação, a pessoa consegue identificar o repositório, a branch e as mudanças afetadas. |

## Decida o que ocupa a janela

- **Sem projeto.** Ofereça abrir uma pasta e retomar projetos recentes que existam. Sem sessão, mostre as opções de iniciar terminal ou abrir arquivo, com seus atalhos reais. Substitua essas ações pelo trabalho assim que começar. Dispense árvores, abas e painéis vazios.
- **Operar o terminal.** Se a pessoa vive no shell, dê a área flexível ao terminal. Mostre projeto, diretório e nome distinguível da sessão ativa. Um seletor basta para alternâncias ocasionais. Abas ajudam na troca frequente. Divida a área só para acompanhar duas saídas ao mesmo tempo, como servidor e testes.
- **Editar e testar.** Quando a correção pede consulta contínua à falha, mantenha a saída perto do editor. Caso contrário, alterne entre eles no mesmo espaço. Deixe a árvore acessível sob demanda quando a pessoa já conhece o arquivo. Abra-a de forma persistente quando navegar pela hierarquia for a tarefa.
- **Revisar Git.** Dê a maior superfície ao diff. Mostre repositório, branch e arquivo em inspeção. Diferencie abrir o diff de incluir alterações no commit. Para muitos arquivos, mantenha uma lista sincronizada. Para um arquivo, um caminho e os comandos de avançar e voltar podem bastar. Sem Git, omita as ações incompatíveis. Com árvore limpa, informe que não há mudanças.

## Preserve continuidade em Gio

Mantenha um struct por sessão viva num mapa indexado pela identidade do projeto, diretório de trabalho e ID próprio da sessão. Rode o processo e a leitura da saída em goroutines e chame `w.Invalidate()` ao receber dados. Use o struct da janela para a seleção atual e o arranjo das áreas. Evite associar estado ao índice da aba. Reordenar, ocultar e alternar não devem encerrar o processo nem recriar a sessão.

| Escopo | O que preservar | Ao retornar |
| --- | --- | --- |
| Projeto ou worktree | Última sessão, documentos abertos, expansão da árvore e larguras escolhidas | Valide caminhos e restaure apenas o que ainda existe. |
| Terminal | Processo, histórico, seleção, posição de leitura e foco | Continue no trecho consultado. Acompanhe novas linhas só se já estava no fim. |
| Documento | Rascunho, cursor, seleção e rolagem | Volte à edição sem perder mudanças locais. |
| Revisão | Arquivo, apresentação do diff e seleção de mudanças | Revalide contra o estado atual do Git, especialmente após trocar de branch. |

Persistir o layout em disco não recupera por si só um processo. Ao reiniciar, identifique sessões encerradas e ofereça reabertura conforme a capacidade real do app. Ao fechar uma sessão ativa, diferencie ocultar de encerrar. Vincule resultados assíncronos à origem para impedir que a resposta do projeto anterior substitua a tela atual.

## Estreitar, navegar e testar

Meça os mínimos úteis da tarefa, por exemplo a quantidade de colunas legíveis do terminal e a largura de código necessária para comparar linhas. Dê limites ao divisor, preserve a proporção escolhida e recalcule linhas e colunas do terminal quando a área mudar. Antes de comprimir o trabalho, recolha a consulta secundária, ofereça o diff unificado ou alterne vistas. Mantenha as [barras por eixo](scrollbars.md) vinculadas ao histórico ou documento real.

Filtre atalhos por área com `key.Filter{Focus: &alvo}` e registre os globais sem `Focus`, para que cada tecla chegue ao alvo com foco. Preserve comandos destinados ao shell e ao editor. Permita navegar entre sessões e áreas sem mouse. Ao fechar a busca, guarde a tag anterior e restaure-a com `key.FocusCmd`. Ao abrir uma sessão, leve o foco à entrada dela. Aplique os [estados de foco sem contorno](gio.md) também nos seletores de sessão.

Teste com um servidor ativo e uma segunda sessão rolada para trás. Troque de projeto, volte, abra um diff, reduza a janela e retorne ao terminal pelo teclado. Confirme processo preservado, foco no destino correto, histórico estável, seleção Git intacta quando válida e ausência de painéis vazios. Complete o [roteiro geral](verification.md).
