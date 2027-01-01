---
name: phoenix-readme
description: Cria ou reescreve o README.md no estilo minimalista do Phoenix IDE, com captura de tela somente quando enviada na chamada.
disable-model-invocation: true
metadata:
  version: "1.1.0"
---

# Phoenix README

Crie ou reescreva o `README.md` na raiz do projeto. Use o idioma da documentação do projeto; na ausência de uma referência, escreva em pt-BR.

Leia o README existente, os manifestos, os scripts e a documentação relevante. Confirme o que o produto faz, como começar e quais links funcionam. Ao reescrever, preserve o sentido dos requisitos, avisos e créditos essenciais, não o texto nem a estrutura.

## Concisão

O README leva o leitor a usar o produto; o resto fica nos guias, na interface ou no código. Uma informação entra somente se, sem ela, o leitor **não consegue começar**, **perde dados ou trabalho** ou **é surpreendido no uso normal**.

- Escreva cada informação uma vez, em uma frase curta: primeiro a ação ou o efeito, sem explicar a causa interna.
- Junte passos simples em um parágrafo de até três frases curtas. Use lista numerada apenas quando a ordem não for óbvia.
- Ponha as limitações relevantes na seção de uso, em até três itens de uma linha. Reserve o callout para perda de dados ou ação irreversível.
- Deixe fora detalhes de implementação, caminhos internos de dados, casos raros, alternativas ao comando principal e o que a interface ou a mensagem de erro já mostra. Se houver um guia que cubra o assunto, aponte para ele.
- Nos requisitos, cite o nome da ferramenta e inclua a versão apenas quando houver um mínimo exigido.

Exemplo de seção no tamanho certo. Antes:

```markdown
## Usar

1. Em **Desligar em**, escolha de 1 a 10 horas. Para outro horário, edite **Hora exata**, que é sempre a que vale.
2. Clique em **Agendar**. O app pode ser fechado.

Um horário que já passou hoje é agendado para amanhã. Só existe um agendamento por vez: use **+1 h** para estender, **Alterar** para trocar o horário ou **Cancelar** para manter o PC ligado.

> [!WARNING]
> No horário, o Windows fecha os apps abertos **sem salvar**.

## Limitações

- O app não acorda um PC suspenso. Se ele suspender antes do horário, o desligamento pode atrasar ou não ocorrer.
- Depois de sair e entrar de novo no Windows, um agendamento anterior aparece como **não confirmado**. Cancele-o antes de criar outro.
- O app usa o **shutdown** do Windows, que não informa o que está pendente. Um cancelamento feito no terminal só é percebido na próxima ação do app.
- O horário fica salvo em **%LOCALAPPDATA%\shutdown-manager\schedule**.
```

Depois:

```markdown
## Usar

Escolha de 1 a 10 horas ou edite **Hora exata** e clique em **Agendar**. O app pode ser fechado. Depois, use **+1 h**, **Alterar** ou **Cancelar** para mudar de ideia.

> [!WARNING]
> No horário, o Windows fecha os apps abertos **sem salvar**.

- Um horário que já passou hoje vale para amanhã.
- Se o PC suspender antes do horário, o desligamento pode atrasar ou não ocorrer.
- Um agendamento **não confirmado** vem de uma sessão anterior do Windows. Cancele-o antes de criar outro.
```

## Destaques

Use apenas negrito para destacar termos e rótulos, sem fundo: `(**pwsh**)` em Markdown ou `<strong>pwsh</strong>` em blocos HTML. Não use código inline para dar ênfase. Mantenha os comandos que o leitor deve executar em blocos de código.

## Cabeçalho

Use este formato, substituindo os exemplos pelos dados do projeto. Omita elementos sem conteúdo confirmado e parágrafos que ficarem vazios.

```html
<p align="center">
  <img src="./assets/logo.png" width="96" height="96" alt="">
</p>

<h1 align="center">Nome do projeto</h1>

<p align="center">
  <strong>O que o produto faz, em uma frase.</strong><br>
  Uma ação concreta que o usuário pode realizar.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Plataforma-Linux-356FA3" alt="Plataforma: Linux">
</p>

<p align="center">
  <a href="./docs/instalacao.md"><strong>Instalar</strong></a> ·
  <a href="#documentação">Documentação</a> ·
  <a href="./CHANGELOG.md">Changelog</a>
</p>
```

Use o logo existente do projeto. Escolha até três badges discretos do Shields.io para plataforma, linguagem e interface. Destaque a ação principal nos links e separe os destinos com ` · `.

## Captura de tela

- **Com print enviado nesta chamada:** use a imagem recebida. Se estiver fora do repositório, copie-a para a pasta de imagens do projeto ou para `assets/`, preservando o formato. Após os links, insira o bloco abaixo com o caminho relativo real e uma descrição breve do que aparece na tela.
- **Sem print nesta chamada:** passe direto ao corpo, sem o bloco inteiro, inclusive o `<br>`. Omita também capturas do README anterior. Não peça, procure ou gere um print.

```html
<br>

<p align="center">
  <img src="./assets/image.png" width="90%" alt="Descrição da tela do aplicativo">
</p>
```

## Corpo

Use Markdown com títulos `##` à esquerda. Mantenha apenas as seções aplicáveis, nesta ordem:

- **Usar:** o fluxo principal, o aviso crítico e as limitações relevantes.
- **Documentação:** agrupe links por tarefa em uma lista curta. Prefira apontar para os guias a reproduzi-los.
- **Integrações:** use `###` por integração, uma frase de uso e o comando necessário.
- **Instalar** ou **Build**, conforme o fluxo principal: liste os requisitos em uma linha, o comando em bloco com a linguagem correta e o caminho do artefato.
- **Desenvolver:** um único bloco com os comandos do dia a dia, cada um com um comentário de poucas palavras. Para publicação e outros processos, aponte para o guia.
- **Licença:** vincule a licença e mantenha os créditos e as exceções relevantes.

Comece cada seção pela informação útil. Corte slogans, repetições do cabeçalho e listas extensas de funcionalidades.

Antes de concluir, releia o corpo frase por frase e corte ou funda toda frase que não passe no critério de **Concisão**. Confirme que os avisos de perda de dados e os requisitos obrigatórios continuam lá. Se um conteúdo cortado do README anterior não existir em outro lugar do projeto, cite-o na resposta ao usuário.

Confira também os caminhos de imagens, links locais e âncoras, compare os comandos com os scripts reais e remova qualquer dado de exemplo restante.
