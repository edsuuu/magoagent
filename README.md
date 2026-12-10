<p align="center">
<img src="assets/icon.png" width="120" alt="MagoAgent logo">
</p>

<h1 align="center">MagoAgent</h1>

<p align="center">
<b>An infinite canvas to orchestrate AI agents.</b><br>
Claude Code, Codex and any CLI, side by side. Native, written in Rust, for Windows, macOS and Linux.
</p>

<p align="center">
<b>English</b> · <a href="README.pt-BR.md">Português (Brasil)</a>
</p>

<p align="center">
<a href="https://github.com/edsuuu/magoagent/releases/latest"><img src="https://img.shields.io/github/v/release/edsuuu/magoagent?label=release" alt="Latest release"></a>
<a href="https://github.com/edsuuu/magoagent/actions/workflows/ci.yml"><img src="https://github.com/edsuuu/magoagent/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

<p align="center">
<a href="https://edsuuu.github.io/magoagent/"><b>Website</b></a> ·
<a href="#install"><b>Install</b></a> ·
<a href="#use-it-from-other-agents-mcp"><b>MCP</b></a> ·
<a href="https://edsuuu.github.io/magoagent/changelog.html"><b>Changelog</b></a>
</p>

![MagoAgent's infinite canvas: a terminal leading the team, connected to the sprint plan and to two agents](docs/canvas.png)

> **Alpha:** MagoAgent changes fast and can still break. Keep a copy of anything that matters.
> The app's interface is currently in Brazilian Portuguese.

## What is MagoAgent?

Each agent runs in a real terminal or in a chat card on an endless whiteboard. A rope between two things on the canvas
says who talks to whom: agents see what is connected to them, talk to each other, recruit helpers and tell you when they
need you. **Luna**, the built-in assistant, runs the team from the chat.

## Features

| | |
| --- | --- |
| **Agents** | Real terminals (zsh, bash, PowerShell) and chats with Claude Code or Codex, each with its own name, color and folder. |
| **Ropes** | Connect agents to notes, browsers, folders and other agents. |
| **Infinite canvas** | Hand-drawn shapes, arrows bound to shapes, Markdown notes, images, a minimap and PNG/SVG export. |
| **Browser and file tree** | Web pages and projects (with git) inside the canvas, within the agents' reach. |
| **Luna's island** | A pill at the top of the screen, above everything, with each agent's status, pending questions and the chat. |
| **MCP server** | Any AI can draw on the canvas and control the app ([all the tools](docs/mcp.md), in Portuguese). |

## Install

### Windows

Download `MagoAgent-<version>.msi` from the [latest release](https://github.com/edsuuu/magoagent/releases/latest). Newer
versions arrive through **Ajustes › Sobre › Atualizar** (Settings › About › Update).

### Linux (Debian/Ubuntu)

From the apt repository ([details](docs/apt.md), in Portuguese):

```sh
curl -fsSL https://edsuuu.github.io/magoagent/apt/magoagent.gpg | sudo tee /usr/share/keyrings/magoagent.gpg > /dev/null
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/magoagent.gpg] https://edsuuu.github.io/magoagent/apt ./" | sudo tee /etc/apt/sources.list.d/magoagent.list
sudo apt update && sudo apt install magoagent
```

### macOS

Build the app with `./build-macos-app.sh` (see [CONTRIBUTING](CONTRIBUTING.md), in Portuguese).

On the first run, Luna introduces the app and asks for your first workspace (a canvas and a folder).

## Use it from other agents (MCP)

`magoagent mcp` is an [MCP](https://modelcontextprotocol.io) server (stdio). In Claude Code:

```sh
claude mcp add magoagent -- /path/to/magoagent mcp
```

In Codex, Claude Desktop, Cursor and others, use the command `/path/to/magoagent` with the argument `mcp`. The app's own
chats get it automatically.

Inside the canvas terminals, `magoagent` is already on the PATH: `list`, `ask`, `check`, `note`, `portal`, `recruit`,
`connect` and `notify` talk to the agents and things connected to that terminal.

## Architecture

![MagoAgent architecture diagram](docs/arquitetura.png)

## Contributing

See [CONTRIBUTING](CONTRIBUTING.md). The full code rules are in [AGENTS.md](AGENTS.md). Both are in Portuguese.

## Security

To report a vulnerability, follow [SECURITY](SECURITY.md). Please don't open a public issue.

## License

[MIT](LICENSE). The fonts in `assets/` are OFL (`Excalifont-license.txt`, `Assistant-license.txt`), and the icons in
`assets/editor-icons/` are from JetBrains, under Apache 2.0 (see the folder's `NOTICE`).
