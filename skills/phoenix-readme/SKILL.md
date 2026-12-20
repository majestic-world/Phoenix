---
name: phoenix-readme
description: Cria ou reescreve o README.md no estilo minimalista do Phoenix IDE, com captura de tela somente quando enviada na chamada.
disable-model-invocation: true
metadata:
  version: "1.0.1"
---

# Phoenix README

Crie ou reescreva o `README.md` na raiz do projeto. Use o idioma da documentação do projeto; na ausência de uma referência, escreva em pt-BR.

Leia o README existente, os manifestos, os scripts e a documentação relevante. Confirme o que o produto faz, como começar e quais links funcionam. Ao reescrever, preserve requisitos, avisos e créditos essenciais.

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

- **Documentação:** agrupe links por tarefa em uma lista curta. Prefira apontar para os guias a reproduzi-los.
- **Integrações:** use `###` por integração, uma frase de uso e o comando necessário.
- **Build:** liste os requisitos em uma linha, o comando em bloco com a linguagem correta e o caminho do artefato. Se o fluxo principal for instalar ou executar, adapte o título e os passos a esse fluxo.
- **Licença:** vincule a licença e mantenha os créditos e as exceções relevantes.

Comece cada seção pela informação útil. Corte slogans, repetições do cabeçalho e listas extensas de funcionalidades.

Antes de concluir, confira os caminhos de imagens, links locais e âncoras, compare os comandos com os scripts reais e remova qualquer dado de exemplo restante.
