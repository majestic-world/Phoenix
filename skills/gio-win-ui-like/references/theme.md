# Cores e materiais

Crie os papéis abaixo uma vez num struct de tema do app, com valores `color.NRGBA` (alfa não pré-multiplicado, o que `paint.ColorOp` e `paint.Fill` esperam). Os valores de 8 dígitos da tabela estão em `RRGGBBAA`. **O alfa vem no fim**, ao contrário do XAML: `#0FFFFFFF` vira `rgba(0xFFFFFF0F)`. Complete os de 6 dígitos com `FF`. Aplique o alfa ao preenchimento, não à árvore inteira: o texto filho mantém o próprio contraste.

```go
func rgba(v uint32) color.NRGBA {
	return color.NRGBA{R: uint8(v >> 24), G: uint8(v >> 16), B: uint8(v >> 8), A: uint8(v)}
}

var darkBase = rgba(0x202020FF)
var darkControl = rgba(0xFFFFFF0F)
```

Passe também `Fg`, `Bg`, `ContrastBg` e `ContrastFg` do `material.Theme` a partir desses papéis, para que os widgets de `material` que o app ainda use acompanhem o tema.

## Da janela ao controle

| Papel | Claro | Escuro |
| --- | --- | --- |
| Base sólida no lugar de Mica | `F3F3F3` | `202020` |
| Base sólida no lugar de Mica Alt | `DADADA` | `0A0A0A` |
| Página sobre a base comum | `FFFFFF80` | `3A3A3A4C` |
| Aba ativa e sua superfície sólida | `F9F9F9` | `282828` |
| Cartão ou cabeçalho de expansor | `FFFFFFB3` | `FFFFFF0D` |
| Corpo expandido | `F6F6F680` | `FFFFFF08` |
| Borda de cartão ou página | `0000000F` | `00000019` |
| Divisor | `0000000F` | `FFFFFF15` |
| Menu sem efeito Acrylic | `F9F9F9` | `2C2C2C` |
| Borda de menu | `0000000F` | `00000033` |
| Véu atrás de diálogo modal | `0000004D` | `0000004D` |

Componha base → página → cartão → controle, omitindo os níveis ausentes. No escuro, por exemplo, a página sobre `202020` resulta em aproximadamente `282828`; o cartão sobre ela, em `333333`. Se todas as regiões ficarem da mesma cor, confira a ordem e o alfa antes de aumentar o contraste. Reserve sombra para superfícies temporárias. O Gio 0.10.3 não oferece Mica nem Acrylic: use as bases sólidas acima e o fundo sólido do menu.

## Interação

Cada sequência segue a ordem indicada na primeira coluna. Troque o preenchimento entre estados em vez de somar camadas de hover e pressão.

| Papel | Claro | Escuro |
| --- | --- | --- |
| Texto principal / secundário / terciário / indisponível | `000000E4` / `0000009E` / `00000072` / `0000005C` | `FFFFFF` / `FFFFFFC5` / `FFFFFF87` / `FFFFFF5D` |
| Controle em repouso / hover / pressão / indisponível | `FFFFFFB3` / `F9F9F980` / `F9F9F94D` / `F9F9F94D` | `FFFFFF0F` / `FFFFFF15` / `FFFFFF08` / `FFFFFF0B` |
| Borda de controle normal / reforçada | `0000000F` / `00000029` | `FFFFFF12` / `FFFFFF18` |
| Linha ou comando discreto em repouso / hover / pressão | transparente / `00000009` / `00000006` | transparente / `FFFFFF0F` / `FFFFFF0A` |
| Campo em edição | `FFFFFF` | `1E1E1EB3` |
| Traço forte de controle e indicador de rolagem | `00000072` | `FFFFFF8B` |
| Foco externo / interno | `000000E4` / `FFFFFFB3` | `FFFFFF` / `000000B3` |
| Texto sobre destaque em repouso / pressão | `FFFFFF` / `FFFFFFB3` | `000000` / `00000080` |
| Sucesso: ícone / fundo | `0F7B0F` / `DFF6DD` | `6CCB5F` / `393D1B` |
| Aviso: ícone / fundo | `9D5D00` / `FFF4CE` | `FCE100` / `433519` |
| Erro: ícone / fundo | `C42B1C` / `FDE7E9` | `FF99A4` / `442726` |

**Destaque do sistema.** Se a integração Windows fornecer as variantes de cor, use `AccentDark1` no claro e `AccentLight2` no escuro para preenchimento, marcador de seleção e linha de edição. Para texto de link, use `AccentDark2` e `AccentLight3`, respectivamente. Sem essas variantes, comece com `0067C0` e `60CDFF` para preenchimento e confira o contraste no fundo real. Use 100%, 90% e 80% de opacidade do preenchimento em repouso, hover e pressão. No estado indisponível, use cores neutras e bloqueie a ação.

**Alto contraste.** Use os papéis de cor do sistema para fundo, texto, seleção, texto selecionado e estado indisponível. Substitua transparências por superfícies sólidas e torne limites e foco explícitos. Combine cor com marcador, ícone ou mensagem, inclusive nos erros de formulário.

Fontes: [recursos de tema do WinUI](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/CommonStyles/Common_themeresources_any.xaml) e [recursos de Acrylic](https://github.com/microsoft/microsoft-ui-xaml/blob/main/controls/dev/Materials/Acrylic/AcrylicBrush_themeresources.xaml).
