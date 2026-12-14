#Requires -Version 7.4
param(
    [Parameter(Mandatory)][string]$AppName,
    [Parameter(Mandatory)][string]$Repository,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Tag,
    [Parameter(Mandatory)][string]$Asset,
    [Parameter(Mandatory)][string[]]$Build,
    [string]$Branch = 'main',
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$total = [Diagnostics.Stopwatch]::StartNew()
$step = 0
$count = $DryRun ? 2 : 8
$interactive = $Host.UI.SupportsVirtualTerminal -and ![Console]::IsOutputRedirected -and
    !$env:CI -and !$env:NO_COLOR -and $env:TERM -ne 'dumb' -and [Console]::WindowWidth -ge 56
if ($interactive) {
    $gold = $PSStyle.Foreground.FromRgb(0xf8cc7a)
    $muted = $PSStyle.Foreground.FromRgb(0x9399ac)
    $green = $PSStyle.Foreground.FromRgb(0x72d6ad)
    $red = $PSStyle.Foreground.FromRgb(0xff807d)
    $bold = $PSStyle.Bold
    $reset = $PSStyle.Reset
    $spinner = [PowerShell]::Create().AddScript({
        param($color, $reset)
        while ($true) {
            foreach ($frame in '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'.ToCharArray()) {
                [Console]::Write("`r  $color$frame$reset")
                Start-Sleep -Milliseconds 85
            }
        }
    }).AddArgument($gold).AddArgument($reset)
}

function Invoke-Step([string]$Label, [scriptblock]$Action) {
    $script:step++
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $ok = $false
    $line = "$muted$step/$count$reset  $Label"
    if ($interactive) {
        [Console]::Write("  ${gold}⠋$reset  $line")
        $null = $spinner.BeginInvoke()
    } else {
        [Console]::Write("  $line")
    }
    try {
        & $Action
        $ok = $true
    } finally {
        if ($interactive) { $spinner.Stop() }
        $elapsed = if ($timer.ElapsedMilliseconds -lt 1000) {
            "$($timer.ElapsedMilliseconds) ms"
        } else {
            '{0:N1} s' -f $timer.Elapsed.TotalSeconds
        }
        if ($interactive) {
            $mark = $ok ? "${green}✓" : "${red}×"
            $padding = ' ' * [Math]::Max(2, 32 - $Label.Length)
            [Console]::WriteLine("`r  $mark$reset  $line$padding$muted$elapsed$reset")
        } else {
            $result = $ok ? 'OK' : 'FALHA'
            [Console]::WriteLine(" - $result ($elapsed)")
        }
    }
}

function Invoke-Tool([string]$Program, [string[]]$Arguments) {
    # Preserve native diagnostics without mixing progress output into JSON or the spinner.
    $PSNativeCommandUseErrorActionPreference = $false
    $lines = & $Program @Arguments 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "$Program saiu com código ${LASTEXITCODE}:`n$($lines -join "`n")"
    }
    $lines | Where-Object { $_ -is [string] }
}

function Assert-ReleaseCommit {
    if ((git branch --show-current) -cne $Branch -or (git rev-parse HEAD) -cne $commit) {
        throw "Publique a partir da $Branch, sem trocar de commit durante o build."
    }
    if (git status --porcelain --untracked-files=all) {
        throw 'Há alterações locais. Faça commit antes de publicar ou use make deploy-preview.'
    }
}

function Assert-Remote {
    $remote = Invoke-Tool git @('ls-remote', '--refs', 'origin', "refs/heads/$Branch", $ref)
    if ($remote -cnotcontains "$commit`trefs/heads/$Branch") {
        throw "A $Branch local difere de origin/$Branch. Sincronize os commits antes de publicar."
    }
    if ((git tag --list $Tag) -or ($remote -match "`trefs/tags/")) {
        throw "A tag $Tag já existe. Use uma nova versão."
    }
    # A renamed origin can still redirect to the official repository. Never publish to a fork.
    $origin = git remote get-url origin
    if ($origin -notmatch '^(?:https://github\.com/|git@github\.com:|ssh://git@github\.com/)([\w.-]+/[\w.-]+?)(?:\.git)?/?$') {
        throw 'O remoto origin precisa apontar para um repositório do github.com.'
    }
    $info = Invoke-Tool gh @('repo', 'view', "github.com/$($Matches[1])", '--json', 'nameWithOwner,latestRelease,viewerPermission') | ConvertFrom-Json
    if ($info.nameWithOwner -cne $Repository -or $info.viewerPermission -notin 'WRITE','MAINTAIN','ADMIN') {
        throw "Confira o destino de origin e a permissão de escrita em $Repository."
    }
    $latest = $info.latestRelease.tagName
    if (!$prerelease -and $latest -and $semver -le [semver]($latest -creplace '^v', '')) {
        throw "A versão $Version precisa superar a release estável $latest."
    }
}

function Get-VerifiedRelease([bool]$Draft) {
    # Read Latest itself for stable releases, not just a release that happens to share the tag.
    $query = @('release', 'view', '--repo', "github.com/$Repository", '--json',
        'tagName,targetCommitish,isDraft,isPrerelease,assets,url,databaseId')
    if ($Draft -or $prerelease) { $query += $Tag }
    $release = Invoke-Tool gh $query | ConvertFrom-Json
    if ($release.tagName -cne $Tag -or $release.targetCommitish -cne $commit -or
        $release.isDraft -ne $Draft -or $release.isPrerelease -ne $prerelease) {
        throw "A release $Tag não corresponde ao commit ou canal esperado."
    }
    $files = @($release.assets | Where-Object name -ceq $name)
    if ($files.Count -ne 1 -or $files[0].state -cne 'uploaded' -or
        $files[0].size -ne $file.Length -or $files[0].digest -cne $digest) {
        throw "O anexo $name no GitHub não corresponde ao instalador local. Confira também a versão do gh."
    }
    # GitHub can use a temporary untagged URL until the draft is published.
    if (!$Draft -and $files[0].url -cne $download) {
        throw "A URL do anexo publicado difere de $download."
    }
    $release
}

$originalEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $commit = git rev-parse HEAD
    $semver = [semver]$Version
    $prerelease = [bool]$semver.PreReleaseLabel
    $name = Split-Path -Leaf $Asset
    if ($Tag -cnotin $Version,"v$Version" -or $Tag.Contains('+') -or $name -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]*$') {
        throw 'Use uma tag SemVer sem metadados e um nome de anexo que o GitHub preserve na URL.'
    }
    $download = "https://github.com/$Repository/releases/download/$Tag/$name"
    $ref = "refs/tags/$Tag"
    $create = @('release', 'create', $Tag, $Asset, '--repo', "github.com/$Repository",
        '--target', $commit, '--title', "$AppName $Tag", '--generate-notes', '--draft')
    $channel = $prerelease ? 'pré-release' : 'Latest'
    if ($prerelease) { $create += '--prerelease' }
    $mode = $DryRun ? 'Prévia' : 'Deploy'
    Write-Host "`n  ${gold}╭─  ─╮  ${bold}$AppName$reset  ${muted}/  $mode · $channel$reset"
    Write-Host "  $gold  ✦     $reset$Repository"
    Write-Host "  ${gold}╰─  ─╯  $Tag  ${muted}·  $($commit.Substring(0, 7))$reset`n"

    if (!$DryRun) {
        Invoke-Step 'Verificar acesso e destino' {
            Assert-ReleaseCommit
            Invoke-Tool gh @('auth', 'status', '--hostname', 'github.com', '--active') | Out-Null
            Assert-Remote
        }
    }
    Invoke-Step 'Compilar e gerar instalador' {
        Invoke-Tool $Build[0] ($Build | Select-Object -Skip 1) | Out-Null
    }
    $file = Invoke-Step 'Conferir versão do instalador' {
        $installer = Get-Item -LiteralPath $Asset
        if (!$installer.Length -or $installer.Name -cne $name -or $installer.VersionInfo.ProductVersion.Trim() -cne $Version) {
            throw "O instalador não corresponde a $name na versão $Version."
        }
        $installer
    }
    $digest = 'sha256:' + (Get-FileHash -LiteralPath $Asset -Algorithm SHA256).Hash.ToLowerInvariant()
    $size = '{0:N2} MiB' -f ($file.Length / 1MB)
    Write-Host "       $muted$Asset  ·  $size`n       $digest$reset"

    if ($DryRun) {
        $arguments = foreach ($arg in $create) { if ($arg -match '\s') { "`"$arg`"" } else { $arg } }
        Write-Host "`n  ${muted}gh $($arguments -join ' ')`n  $download$reset"
        $summary = 'Prévia concluída. Nada foi publicado.'
    } else {
        Invoke-Step "Conferir $Branch e tag" {
            Assert-ReleaseCommit
            Assert-Remote
        }
        $url = Invoke-Step 'Enviar rascunho ao GitHub' { Invoke-Tool gh $create }
        Write-Host "       $gold$url$reset"
        $draft = Invoke-Step 'Verificar anexo no GitHub' {
            $result = Get-VerifiedRelease $true
            if ($result.url -cne $url) { throw 'O rascunho encontrado não é o que acabou de ser criado.' }
            $result
        }
        Invoke-Step "Publicar e verificar $channel" {
            # Uploads can outlast another release. Recheck before making this draft visible.
            Assert-Remote
            $publish = @('api', '--hostname', 'github.com', '--method', 'PATCH',
                "repos/$Repository/releases/$($draft.databaseId)", '-F', 'draft=false', '--silent')
            if (!$prerelease) { $publish += @('-f', 'make_latest=true') }
            Invoke-Tool gh $publish | Out-Null
            Get-VerifiedRelease $false | Out-Null
        }
        Write-Host "       $gold$download$reset"
        Invoke-Step 'Sincronizar tag local' {
            Invoke-Tool git @('fetch', '--no-tags', 'origin', "${ref}:${ref}") | Out-Null
            if ((git rev-parse "${ref}^{commit}") -cne $commit) {
                throw "A tag $Tag não aponta para o commit publicado."
            }
        }
        $summary = "Release $Tag publicada."
    }
    $duration = '{0:N1} s' -f $total.Elapsed.TotalSeconds
    Write-Host "`n  $green$bold$summary$reset  $muted$duration$reset`n"
} catch {
    [Console]::Error.WriteLine("`n  ${red}Falha:$reset $($_.Exception.Message)")
    exit 1
} finally {
    if ($interactive) { $spinner.Dispose() }
    [Console]::OutputEncoding = $originalEncoding
}
exit 0
