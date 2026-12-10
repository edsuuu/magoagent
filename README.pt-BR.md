<p align="center">
<img src="assets/icon.png" width="120" alt="Logo do MagoAgent">
</p>

<h1 align="center">MagoAgent</h1>

<p align="center">
<b>Um canvas infinito para orquestrar agentes de IA.</b><br>
Claude Code, Codex e qualquer CLI, lado a lado. Nativo em Rust, para Windows, macOS e Linux.
</p>

<p align="center">
<a href="README.md">English</a> · <b>Português (Brasil)</b>
</p>

<p align="center">
<a href="https://github.com/edsuuu/magoagent/releases/latest"><img src="https://img.shields.io/github/v/release/edsuuu/magoagent?label=release" alt="Última release"></a>
<a href="https://github.com/edsuuu/magoagent/actions/workflows/ci.yml"><img src="https://github.com/edsuuu/magoagent/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT-blue" alt="Licença MIT"></a>
</p>

<p align="center">
<a href="https://edsuuu.github.io/magoagent/pt-br/"><b>Site</b></a> ·
<a href="#instalar"><b>Instalar</b></a> ·
<a href="#usar-com-outros-agentes-mcp"><b>MCP</b></a> ·
<a href="https://edsuuu.github.io/magoagent/pt-br/changelog.html"><b>Changelog</b></a>
</p>

![O canvas infinito do MagoAgent: um terminal que rege o time, ligado ao plano da sprint e a dois agentes](docs/canvas.png)

> **Alpha:** o MagoAgent muda rápido e ainda pode quebrar. Guarde uma cópia do que importa.

## O que é o MagoAgent?

Cada agente roda num terminal de verdade ou num cartão de chat em cima de um quadro sem fim. Uma corda entre duas coisas
do canvas diz quem fala com quem: os agentes enxergam o que está ligado a eles, conversam entre si, recrutam ajudantes e
avisam quando precisam de você. A **Luna**, a assistente do app, rege o time pelo chat.

## Destaques

| | |
| --- | --- |
| **Agentes** | Terminais de verdade (zsh, bash, PowerShell) e chats com Claude Code ou Codex, cada um com nome, cor e pasta. |
| **Cordas** | Ligam agentes a notas, navegadores, pastas e outros agentes. |
| **Canvas infinito** | Formas com traço à mão, setas presas às formas, notas em Markdown, imagens, minimapa e exportação PNG/SVG. |
| **Navegador e árvore de arquivos** | Páginas e projetos (com git) dentro do canvas, ao alcance dos agentes. |
| **Ilha da Luna** | Uma pílula no topo da tela, por cima de tudo, com o estado de cada agente, as perguntas pendentes e o chat. |
| **Servidor MCP** | Qualquer IA desenha no canvas e controla o app ([todas as ferramentas](docs/mcp.md)). |

## Instalar

### Windows

Baixe o `MagoAgent-<versão>.msi` da [última release](https://github.com/edsuuu/magoagent/releases/latest). As versões
novas chegam por **Ajustes › Sobre › Atualizar**.

### Linux (Debian/Ubuntu)

Pelo repositório apt ([detalhes](docs/apt.md)):

```sh
curl -fsSL https://edsuuu.github.io/magoagent/apt/magoagent.gpg | sudo tee /usr/share/keyrings/magoagent.gpg > /dev/null
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/magoagent.gpg] https://edsuuu.github.io/magoagent/apt ./" | sudo tee /etc/apt/sources.list.d/magoagent.list
sudo apt update && sudo apt install magoagent
```

### macOS

Compile e gere o app com `./build-macos-app.sh` (veja o [CONTRIBUTING](CONTRIBUTING.md)).

Na primeira vez, a Luna apresenta o app e pede o primeiro espaço de trabalho (um quadro e uma pasta).

## Usar com outros agentes (MCP)

`magoagent mcp` é um servidor [MCP](https://modelcontextprotocol.io) (stdio). No Claude Code:

```sh
claude mcp add magoagent -- /caminho/para/magoagent mcp
```

No Codex, Claude Desktop, Cursor e outros, use o comando `/caminho/para/magoagent` com o argumento `mcp`. Os chats do
próprio app já recebem o MCP sozinhos.

Dentro dos terminais do canvas, o `magoagent` já está no PATH: `list`, `ask`, `check`, `note`, `portal`, `recruit`,
`connect` e `notify` falam com os agentes e as coisas ligadas ao terminal.

## Arquitetura

![Diagrama da arquitetura do MagoAgent](docs/arquitetura.png)

## Contribuir

Veja o [CONTRIBUTING](CONTRIBUTING.md). As regras completas do código ficam no [AGENTS.md](AGENTS.md).

## Segurança

Para relatar uma falha, siga o [SECURITY](SECURITY.md). Não abra uma issue pública.

## Licença

[MIT](LICENSE). As fontes em `assets/` são OFL (`Excalifont-license.txt`, `Assistant-license.txt`), e os ícones em
`assets/editor-icons/` são da JetBrains, sob Apache 2.0 (veja o `NOTICE` da pasta).
