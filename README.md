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
- [Phoenix Web: acesso privado e instalação no celular](docs/preferencias.md#phoenix-web)
- [Phoenix Web: arquitetura e invariantes](docs/phoenix-web.md)

## Integrações

### Skills para agentes

Na raiz do projeto, escolha as [skills](skills/) que deseja instalar:

```bash
npx skills add majestic-world/Phoenix
```

Para atualizar, use `npx skills update`. Para instalar em todos os projetos, atualizar e remover pela IDE, abra **Preferências → Skills**.

### Extensões do Oh My Pi

- `phoenix-endpoint`: gerencie provedores e modelos com `/endpoint`.
- `phoenix-turn-time`: veja a duração e o consumo de tokens de cada turno.

```bash
omp plugin marketplace add majestic-world/Phoenix
omp plugin install phoenix-endpoint@phoenix
omp plugin install phoenix-turn-time@phoenix
```

Reinicie a sessão do OMP após a instalação.

## Build

Requisitos: Make, Rustup, MSVC x64, Windows SDK e Node.js 22.12+ com npm. A primeira compilação baixa as dependências da interface web pelo lockfile. O Cargo recompila a interface quando os arquivos de entrada mudam. O executável de distribuição já contém a PWA e não exige Node.js no computador de destino.

```powershell
make build
```

Executável: `target\release\phoenix.exe`. No Windows 10, mantenha a pasta `conpty` ao lado do executável; o instalador e os alvos `make build`, `make dev` e `make run` preparam esse componente automaticamente.

Com Node.js e Inno Setup 6, `make dist` gera o instalador local. Use `make deploy-preview` para conferir a release sem publicar. Veja [como publicar com `make deploy`](docs/atualizacoes.md#publicar-no-github).

## Licença

[MIT](LICENSE) © 2026 Majestic World Studio. A [fonte Inter](assets/fonts/LICENSE.txt) e os [ícones de arquivos](assets/file-icons/LICENSE.txt) têm licenças próprias.
