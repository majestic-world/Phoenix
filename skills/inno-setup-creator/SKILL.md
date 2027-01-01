---
name: inno-setup-creator
description: Cria ou adapta instaladores Windows com Inno Setup no estilo do Phoenix, com poucas etapas e compilador configurado no Makefile. Use para criar um instalador, gerar ou ajustar um setup.iss ou adicionar make dist a um app Windows.
metadata:
  version: "1.0.0"
---

# Inno Setup Creator

Entregue um `setup.iss` na raiz do projeto e um alvo no Makefile que gera o instalador em `dist/`.

## 1. Levante os dados do app

Leia o manifesto, o Makefile, os scripts de build e qualquer `.iss` existente. Obtenha nome, publicador, URL, executável de release, arquivos que o acompanham (DLLs, recursos), ícone `.ico`, arquitetura e a fonte única da versão.

**Se já houver instalador, adapte-o.** Preserve `AppId`, `PrivilegesRequired`, `DefaultDirName`, nome do arquivo gerado e comportamentos próprios do app: mudá-los quebra a atualização de quem já instalou ou o self-update.

## 2. Localize o compilador

Procure `ISCC.exe` nas pastas padrão, nesta ordem:

1. `C:\Program Files (x86)\Inno Setup *\`
2. `C:\Program Files\Inno Setup *\`
3. `%LOCALAPPDATA%\Programs\Inno Setup *\`

Use a versão mais recente encontrada. O estilo exige Inno Setup 6.6 ou superior; se a instalada for anterior, peça ao usuário que a atualize.

**Se não encontrar, pergunte ao usuário o caminho do `ISCC.exe`** e confirme que o arquivo existe antes de continuar. Não instale o Inno Setup por conta própria nem grave um caminho suposto.

## 3. Crie o script

Copie [assets/setup.iss](assets/setup.iss) e troque todos os valores de exemplo do topo. Gere um GUID novo para `MyAppId` (`[guid]::NewGuid()` no PowerShell). Inclua em `[Files]` tudo o que o executável precisa para rodar e ajuste as diretivas de arquitetura se o app não for x64.

### Aparência

Mantenha `WizardStyle=modern windows11`, as imagens padrão do Inno e o ícone do app em `SetupIconFile`. Se o projeto só tiver PNG, converta-o para um `.ico` com vários tamanhos, até 256 px.

### Etapas

O fluxo tem três telas: opções com o botão **Instalar**, progresso e conclusão com a opção de abrir o app.

- **Nunca inclua licença no assistente:** sem `LicenseFile` e sem página própria de termos, mesmo que o projeto tenha um `LICENSE`. Omita também `InfoBeforeFile` e `InfoAfterFile`. Arquivos de licença exigidos por dependências podem ser copiados em `[Files]`, sem tela.
- Coloque novas opções em `[Tasks]`, na tela que já existe, em vez de criar páginas.
- Se remover todas as tarefas, remova também a seção `[Code]` e use `DisableReadyPage=no`. Sem isso, a instalação começa ao abrir o arquivo, sem confirmação.
- Mantenha `PrivilegesRequired=lowest`, que evita o UAC. Use `admin` só se o app precisar, como em serviços e drivers.

### Apps que abrem terminais

Se o app abre shells ou outros programas do usuário, adicione `RedirectionGuard=no` em `[Setup]`. O app aberto pela tela final herda essa proteção, e seus processos deixam de atravessar junctions criadas pelo usuário, o que esconde CLIs do `PATH`.

## 4. Configure o Makefile

Grave o caminho encontrado na variável `ISCC`, com barras normais e sem aspas. Crie o Makefile se não existir; se existir, preserve a receita padrão e a convenção de nomes dos alvos. Use tabulação nas receitas.

```makefile
ISCC ?= C:/Program Files (x86)/Inno Setup 6/ISCC.exe

.PHONY: dist
# Keeps Git's sh from rewriting ISCC switches such as /Q as paths.
dist: export MSYS2_ARG_CONV_EXCL := *
dist: build
	"$(ISCC)" /Q "/DMyAppVersion=$(VERSION)" setup.iss
```

- `build` deve gerar o binário de release. Use o alvo equivalente do projeto.
- Obtenha `VERSION` da fonte única da versão, sem copiar o número para o Makefile ou o `.iss`.
- `?=` permite trocar o compilador em outra máquina com a variável de ambiente `ISCC` ou com `make dist ISCC=<caminho>`.
- Se o instalador for gerado por um script, exporte `ISCC` no Makefile e faça o script lê-la.
- Inclua `dist/` no `.gitignore`.

## 5. Verifique

- Execute `make dist` e confira o arquivo em `dist/`, com nome, ícone e versão corretos.
- Abra o instalador e confira as telas. A primeira deve mostrar **Instalar**, no idioma do Windows, sem licença, escolha de idioma ou de pasta. Sem acesso à interface, diga que essa parte não foi verificada.
- Peça autorização antes de instalar na máquina do usuário. Se autorizado, confira o atalho, a abertura do app e a desinstalação.

Informe o caminho do instalador, o valor de `ISCC` e o que não foi verificado.
