# Rolagem

Antes de desenhar uma barra, confira se o componente já fornece a dele; os guias de [Gio](gio.md) e [GPUI](gpui.md) mostram a opção pronta. Use este roteiro em barra própria, editor, terminal ou superfície com desenho próprio.

Avalie cada eixo separadamente, com a mesma fonte de métricas para roda, teclado, arraste e desenho. Hover e arraste só reforçam o contraste; não há temporizador de ocultação.

1. Meça o conteúdo no mesmo quadro em que desenha a barra, depois do layout dele. Usar só a medida anterior esconde a barra no primeiro quadro. Recalcule ao filtrar, expandir, redimensionar, trocar fonte ou receber dados.
2. Use a mesma unidade para a extensão visível `V`, o deslocamento máximo `M` e a distância desde o início `d`, entre `0` e `M`. Se `M <= 0`, retire a barra, encerre o arraste e libere a área de clique.
3. Em um trilho de comprimento `T`, o indicador mede `L = min(T, max(24, T * V / (V + M)))` e começa em `(T - L) * d / M`. Se `T == L`, mantenha-o visível e não divida pelo curso.
4. Ao pressionar o indicador, guarde a distância `grab` até o início dele; no clique no trilho, use `L / 2`. Durante o arraste, `d = M * clamp((ponteiro - início - grab) / (T - L), 0, 1)`. Acompanhe o ponteiro fora do trilho até soltar.
5. Reserve 12–14 px para o alvo e 6–8 px para o indicador arredondado, sem contorno. Com dois eixos, deixe livre o canto. Não cubra a última linha, coluna ou ação.
6. A barra não deixa o clique chegar ao item de trás, e a roda sobre ela continua rolando o conteúdo.

Cada região tem estado de rolagem próprio. Cabeçalhos, filtros e totais ficam fora do corpo que rola; em tabela com cabeçalho fixo, sincronize as colunas com o deslocamento horizontal.
