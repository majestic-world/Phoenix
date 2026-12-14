#Requires -Version 7.4
param([switch]$DryRun)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')

$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -ceq 'phoenix').version
if (!$version) { throw 'Pacote phoenix não encontrado no Cargo.toml.' }

# Installed clients compare the entire download URL literally, including the tag and basename.
& ./skills/phoenix-pipeline-deploy/scripts/github-release.ps1 `
    -AppName 'Phoenix IDE' -Repository 'majestic-world/Phoenix' `
    -Version $version -Tag $version -Asset 'dist/Phoenix.Installer.exe' `
    -Build @('node', 'scripts/dist.mjs', '--deploy') -DryRun:$DryRun
exit $LASTEXITCODE
