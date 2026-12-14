---
name: phoenix-pipeline-deploy
description: Cria ou adapta make deploy e make deploy-preview para GitHub Releases, preservando o contrato de atualização dos apps já instalados.
disable-model-invocation: true
metadata:
  version: "1.0.0"
---

# Phoenix Pipeline Deploy

Implemente a publicação no projeto atual. **Configurar o deploy não autoriza publicar, criar rascunhos remotos, enviar commits ou alterar tags.** Valide com a prévia.

## 1. Descubra o contrato antes de escolher nomes

Leia as receitas de build e distribuição, a fonte da versão, o instalador, o remoto e as releases existentes. Identifique o repositório canônico, a branch de publicação, o formato da tag e os arquivos entregues. Confira redirecionamentos de repositórios renomeados. Reutilize o build local e mantenha os comandos existentes.

Procure o consumidor da atualização no código, nas dependências, nos testes e na documentação. Se houver self-update, confira também o cliente da última versão distribuída e os metadados de uma release que ele aceita. Registre no adaptador as restrições que não aparecem no build:

- Feed, canal, condição para uma versão ser mais nova, prefixo da tag e regras de pré-release.
- Nome exato de cada anexo por plataforma, extensão, maiúsculas e URL final, inclusive normalização de espaços pelo provedor.
- Manifestos, tamanhos, hashes, assinaturas, identidade do instalador e ordem de publicação. Assine antes de calcular hashes. Disponibilize os binários antes do índice ou canal que os anuncia.

**O cliente já instalado é o contrato.** Se ele espera um nome fixo, preserve-o mesmo quando o arquivo de distribuição local tem outro nome. Não flexibilize o updater para acomodar o pipeline. Se código e histórico divergirem, resolva a divergência antes de habilitar a publicação. Sem self-update, mantenha a convenção existente; em projeto novo, prefira `v<versão>` e um anexo versionado.

## 2. Instale o fluxo

Para um instalador Windows com versão em `ProductVersion`, SemVer e GitHub Releases, copie [scripts/github-release.ps1](scripts/github-release.ps1) para `scripts/github-release.ps1` no projeto de destino. Mantenha uma única cópia no projeto. A skill instalada não pode ser uma dependência em tempo de execução. O script inclui progresso, duração, modo texto, verificação da branch e da tag, rascunho, integridade, promoção e sincronização da tag.

Crie `scripts/deploy.ps1` como adaptador. Exemplo para um pacote Cargo único, com `make dist` gerando um instalador de nome fixo e tag sem prefixo. Substitua os valores pelo contrato levantado:

```powershell
#Requires -Version 7.4
param([switch]$DryRun)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -ceq 'example').version
if (!$version) { throw 'Pacote example não encontrado.' }
& "$PSScriptRoot/github-release.ps1" -AppName 'Example' -Repository 'owner/example' `
    -Branch 'main' -Version $version -Tag $version -Asset 'dist/Example.Installer.exe' `
    -Build @('make', '-s', '--no-print-directory', 'dist') -DryRun:$DryRun
exit $LASTEXITCODE
```

Passe o executável e os argumentos separados em `-Build`. O build deve usar o lockfile, gerar o anexo na pasta esperada e propagar falhas. Para Inno Setup, preserve o `AppId` e o escopo de instalação. Use a versão completa em `VersionInfoProductTextVersion` e somente a parte numérica em `VersionInfoVersion`. Se precisar de outro nome só para o deploy, use `/F` no ISCC. Preserve o caminho configurável do compilador.

Acrescente os alvos abaixo sem substituir a receita padrão do Makefile. Use tabulação na receita.

```makefile
.PHONY: deploy deploy-preview
deploy deploy-preview:
	@pwsh -NoProfile -NonInteractive -File scripts/deploy.ps1 $(if $(filter deploy-preview,$@),-DryRun)
```

Para outro empacotador, plataforma, formato de versão, feed ou conjunto de anexos, adapte a cópia ou implemente o fluxo nas ferramentas nativas do projeto. Substitua a leitura de `ProductVersion` pela verificação equivalente do pacote. Verifique **todos** os anexos e assinaturas antes de tornar a atualização visível. Não troque uma verificação exigida pelo cliente por uma verificação mais fraca. Se o host não oferecer rascunhos, publique o manifesto de descoberta por último.

## 3. Prove o fluxo sem publicar

- Execute `make deploy-preview` em uma árvore de trabalho com alterações. Confira o artefato real, versão, destino, tag, canal, tamanho, SHA-256 e URL planejada. A prévia não deve exigir autenticação nem gravar no remoto.
- Em ambiente isolado, exercite os bloqueios de branch errada, árvore suja, remoto divergente, tag existente, versão regressiva e anexo inválido. Confira que pré-releases não promovem o canal estável e que uma falha mantém o rascunho sem publicação. Não teste contra o remoto real com comandos de escrita.
- Com self-update, passe metadados representativos da nova release pelo seletor do cliente existente e exercite a rejeição de anexos adulterados. Compare os resultados com a última release válida. Preserve os testes de download e instalação.
- Documente pré-requisitos, prévia, publicação, recuperação de rascunhos e o contrato do canal no local habitual do projeto. Informe o que foi verificado e o que depende de uma publicação autorizada.
