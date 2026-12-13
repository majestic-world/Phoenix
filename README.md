<p align="center">
  <img src="./assets/phoenix.png" width="96" height="96" alt="">
</p>

<h1 align="center">Phoenix IDE</h1>

<p align="center">
  <strong>Terminais, agentes e Git em uma IDE nativa para Windows.</strong><br>
  Use PowerShell, Codex, Claude Code, Oh My Pi e OpenCode em abas por projeto.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Plataforma-Windows%2011%20x64-356FA3" alt="Plataforma: Windows 11 x64">
  <img src="https://img.shields.io/badge/Rust-2024-D9AB63?logo=rust&amp;logoColor=white" alt="Rust 2024">
  <img src="https://img.shields.io/badge/UI-GPUI-57606A" alt="Interface: GPUI">
</p>

<p align="center">
  <a href="https://github.com/majestic-world/Phoenix/releases/latest"><strong>Baixar instalador</strong></a> ·
  <a href="#documentação">Documentação</a> ·
  <a href="./CHANGELOG.md">Changelog</a>
</p>

<br>

<p align="center">
  <img src="./assets/image.png" width="90%" alt="Phoenix IDE: projetos e worktrees à esquerda, seletor de sessões ao centro e painéis de Arquivos e Git à direita">
</p>

## Documentação

- [Projetos, terminal e navegador](docs/projetos-e-terminal.md)
- [Chat dos agentes](docs/chat.md) e [Arquivos e Git](docs/arquivos-e-git.md)
- [Preferências](docs/preferencias.md), [Atualizações](docs/atualizacoes.md) e [Verificação no Windows](docs/testes.md)

## Integrações

<details>
<summary>Skills para agentes</summary>

O Phoenix distribui cinco skills em `skills/`: `phoenix-start-repository`, `phoenix-create-plan`, `phoenix-implement-plan`, `phoenix-code-review` e `phoenix-clean-repository`. Elas são instaladas no agente, independentemente do aplicativo Windows.

Na raiz do projeto que vai usar as skills, escolha quais instalar ou indique uma pelo nome:

```bash
npx skills add majestic-world/Phoenix
npx skills add majestic-world/Phoenix --skill phoenix-create-plan
```

Use `npx skills check` para consultar atualizações e `npx skills update` para aplicá-las. O [CLI `skills`](https://github.com/vercel-labs/skills) acompanha o conteúdo publicado no Git; `metadata.version` identifica a versão de cada skill, independentemente da versão do IDE. Mantenha `skills-lock.json` no projeto consumidor para reproduzir a instalação.

As dependências do fluxo original são separadas: `phoenix-start-repository` usa `setup-matt-pocock-skills`; `phoenix-implement-plan` usa `tdd` e `code-review` (não `phoenix-code-review`). A passagem opcional de plano para spec usa `to-spec`.

</details>

<details>
<summary>Extensões do Oh My Pi</summary>

O [marketplace do OMP](https://github.com/can1357/oh-my-pi/blob/main/docs/marketplace.md) permite instalar as extensões separadamente, sem npm. `phoenix-endpoint` adiciona o comando `/endpoint` para gerenciar provedores e modelos; `phoenix-turn-time` mostra duração e tokens ao fim de cada turno.

```bash
omp plugin marketplace add majestic-world/Phoenix
omp plugin install phoenix-endpoint@phoenix
omp plugin install phoenix-turn-time@phoenix
```

Para atualizar, primeiro busque o catálogo e depois atualize as extensões instaladas:

```bash
omp plugin marketplace update phoenix
omp plugin upgrade phoenix-endpoint@phoenix
omp plugin upgrade phoenix-turn-time@phoenix
```

Reinicie a sessão do OMP para carregar os módulos novos. A instalação é por usuário; use `--scope project` na instalação e na atualização se quiser limitar a extensão ao projeto atual. Se já usa uma cópia manual da extensão, retire-a da pasta de carregamento antes de reiniciar para evitar o carregamento em duplicidade.

No Windows, o OMP 19.4.8 pode confirmar a instalação e ainda falhar em `omp plugin list` com `EUNKNOWN: realpath` no vínculo do plugin. Nesse caso, o catálogo foi instalado, mas isso não confirma que a extensão está ativa. Verifique `/endpoint` ou o indicador de duração numa nova sessão antes de retirar sua instalação anterior em definitivo.

</details>

## Build

Requisitos: Rustup, compilador MSVC x64 e Windows SDK. Git for Windows é necessário para o painel Git. As CLIs dos agentes são instaladas por você.

```powershell
cargo build --locked --release --bin phoenix
.\target\release\phoenix.exe
```

Com `make`:

| Comando | Ação |
| --- | --- |
| `make build` | compila em release |
| `make run` | abre o perfil `fast` |
| `make dev` | abre em debug |
| `make dist` | gera `dist\Phoenix Installer.exe` com saída por etapas (requer Node.js e Inno Setup 6; use `ISCC=<caminho>` se ele estiver em outra pasta) |
