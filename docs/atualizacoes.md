# Atualizações no Windows

Ao abrir, o Phoenix consulta em segundo plano a [release mais recente](https://github.com/majestic-world/Phoenix/releases/latest). Se houver uma versão mais nova com instalador, aparece um aviso no canto inferior direito. Você pode dispensá-lo ou acompanhar o download ali. Sem conexão, sem instalador ou sem versão nova, o Phoenix abre normalmente e não mostra erro.

Depois do download, o Phoenix avisa se há documentos não salvos ou sessões que serão encerradas, abre o Inno Setup e sai. A instalação fica a cargo do assistente.

## Publicar no GitHub

Além dos [requisitos de build](../README.md#build), use Git e Inno Setup 6. Defina a variável de ambiente `ISCC` com o caminho de `ISCC.exe` se o compilador estiver fora da pasta padrão. O GitHub CLI só é necessário para publicar.

1. Atualize a versão em `Cargo.toml` e rode `cargo check` para sincronizar `Cargo.lock`.
2. Rode `make deploy-preview` em qualquer branch. A prévia compila, gera `dist/Phoenix.Installer.exe` e mostra o destino, a tag e o SHA-256 sem publicar. `make dist` continua gerando `dist/Phoenix Installer.exe` para uso local.
3. Faça commit e envie a `main` ao GitHub. Na worktree da `main`, com a árvore limpa e sincronizada, autentique o GitHub CLI atualizado com `gh auth login` em uma conta com acesso de escrita.
4. Rode `make deploy`. O comando gera notas automáticas, envia o instalador para um rascunho e confere nome, tamanho e SHA-256 antes de publicar. Depois, verifica a release e traz a tag para o Git local. Para saída sem cores, defina a variável de ambiente `NO_COLOR` com valor `1`.

A tag segue a versão sem `v`. Uma versão estável precisa superar a **Latest** atual. Uma pré-release como `0.16.0-rc.1` não substitui a **Latest**. O atualizador exige o nome `Phoenix.Installer.exe` e a URL oficial, sem a versão no nome do arquivo.

Tags existentes não são sobrescritas. Se houver falha após o envio, confira o rascunho ou a release no GitHub antes de repetir o comando.
