<div align="center">
  <h1>Knowledge for Tern</h1>
  <p><strong>Browse, edit and graph an Obsidian-style Markdown vault inside a Tern block. Everything stays on your machine.</strong></p>

![Rust](https://img.shields.io/badge/Rust-2021-dea584?logo=rust&logoColor=white)
![Luau](https://img.shields.io/badge/Luau-plugin-00a2ff?logo=lua&logoColor=white)
![WebGL2](https://img.shields.io/badge/WebGL2-graph-990000?logo=webgl&logoColor=white)
![Tern](https://img.shields.io/badge/Tern-0.9.51%2B-6e56cf)
[![check](https://github.com/deluminor/tern-plugins/actions/workflows/check.yml/badge.svg)](https://github.com/deluminor/tern-plugins/actions/workflows/check.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

</div>

## Table of Contents

- [Overview](#overview)
- [Features](#features)
- [Tech Stack](#tech-stack)
- [Architecture](#architecture)
- [Project Structure](#project-structure)
- [Getting Started](#getting-started)
- [Usage](#usage)
- [Available Scripts](#available-scripts)
- [Testing](#testing)
- [Limitations](#limitations)
- [Contributing](#contributing)
- [License](#license)

## Overview

Knowledge is a [Tern](https://github.com/stencil-hq/tern-sdk) plugin that opens any folder of Markdown notes,
including an Obsidian vault, as a block in your terminal workspace. Read and edit notes, follow wikilinks and
backlinks, tick tasks, and explore the whole vault as an interactive 3D graph without switching apps.

It works on plain files. Nothing is uploaded, indexed remotely or synced: the plugin opens no network listener,
makes no network request, and CI fails if the helper ever links a network crate.

**Status:** usable day to day on macOS. Notes, editing, search, live rescans and the graph are complete and
covered by tests. Creating and renaming notes is not supported yet.

## Features

| Area | What you get |
| --- | --- |
| **Vault browser** | File tree, search over titles, tags and aliases (<kbd>/</kbd>), live rescans when files change on disk |
| **Notes** | Rendered preview or raw source, frontmatter properties, callouts (click to fold), highlights, images, embeds |
| **Links** | `[[wikilinks]]` with aliases and `#heading` targets, Markdown links, outgoing links and backlinks under every note |
| **Tasks** | Checkboxes save straight to the file, including tasks inside embedded notes |
| **Safe editing** | Drafts survive switching notes; saves are revision-checked, so an outside edit is never silently overwritten |
| **3D graph** | WebGL2 force-directed graph: orbit, zoom, drag notes, click to open; the open note and its neighbours glow |
| **Layouts** | Wide (≥ 120 columns): tree │ note │ graph. Narrow: Tree / Note / Graph tabs |
| **Comfort** | Follows Tern's light and dark tokens and respects Reduce Motion |

## Tech Stack

| Layer | Technology |
| --- | --- |
| Plugin halves | Luau (`--!strict`) against the Tern plugin API |
| Helper | Rust 2021: `pulldown-cmark` 0.13, `serde-saphyr` 1, `notify` 8, `sha2` 0.10 |
| Graph page | Plain JavaScript and WebGL2, no dependencies or build step |
| Protocol | JSON Lines over the helper's stdin / stdout |
| Tests | `cargo test`, a Luau harness on `mlua` 0.11, `node --test` |
| CI | GitHub Actions on macOS: fmt, clippy `-D warnings`, all tests |

The helper is a separate binary so that parsing, layout and file I/O run natively and off Tern's UI thread; the Luau
halves only route events and apply the views it returns.

## Architecture

![Knowledge for Tern architecture](docs/diagrams/images/architecture.png)

- **Luau halves.** `host.luau` starts one helper per Tern host, forwards block input and applies the view patches
  that come back. `window.luau` claims `tern-knowledge:` links from the graph page.
- **Helper.** `protocol/` routes requests; `app/` and `view/` hold per-pane state and build the view tree;
  `markdown/` renders notes; `engine/` scans, watches and writes the vault; `graph/` lays notes out in 3D.
- **Graph page.** A static WebGL2 page in a Tern `web` node. The helper writes each layout next to it, and the
  selected note travels in the URL hash, so selecting never reloads the page.

Clicking a note in the graph travels back to the helper like this:

```mermaid
sequenceDiagram
    participant Page as Graph page
    participant Window as window.luau
    participant Host as host.luau
    participant Helper as knowledge-helper

    Page->>Window: window.open("tern-knowledge:open?p=…")
    Window->>Host: types the payload into the pane between private-use marks
    Host->>Helper: event: action g.open with the note path
    Helper-->>Host: new view with the note open
```

The diagram's interactive version, with links to the source lines behind each box, is
[docs/diagrams/architecture.html](docs/diagrams/architecture.html). Internals, limits and measurements are in
[docs/knowledge.md](docs/knowledge.md).

## Project Structure

```text
.
├── plugins/knowledge/          # The Tern plugin package
│   ├── plugin.toml             # Manifest: block, styles, host and window halves
│   ├── host.luau               # Block lifecycle, helper bridge, link collector
│   ├── window.luau             # Reduce Motion lookup, tern-knowledge: link route
│   ├── src/                    # Luau modules: bridge, effects, panes, views, link
│   ├── styles/                 # Block CSS on Tern tokens
│   └── web/                    # WebGL2 graph page: camera, simulation, shaders, input
├── crates/
│   ├── knowledge-helper/       # Rust helper binary
│   │   └── src/
│   │       ├── engine/         # Scan, links, watcher, revision-safe writes, path safety
│   │       ├── markdown/       # Obsidian-flavoured Markdown → Tern view nodes
│   │       ├── graph/          # Projection, Barnes–Hut layout, page publishing
│   │       ├── app/            # Per-pane state: tree, note, drafts, search, layout
│   │       ├── view/           # View tree builders
│   │       └── protocol/       # Wire types, routing, jobs, patch diffing
│   └── luau-harness/           # Runs the plugin Luau against a mocked Tern API
├── tests/web/                  # node --test suite for the graph page
├── docs/                       # Internals and the architecture diagram
└── scripts/                    # build.sh, check.sh
```

## Getting Started

### Prerequisites

- **Tern** 0.9.51 or newer
- **Rust** stable toolchain: `curl https://sh.rustup.rs -sSf | sh`
- **macOS**: the tested platform. The helper is portable Rust, but the folder picker uses the macOS dialog.
- **Node.js** 18+ only to run the graph page tests

### Installation

```bash
git clone https://github.com/deluminor/tern-plugins.git
cd tern-plugins

scripts/build.sh                    # builds plugins/knowledge/bin/knowledge-helper
tern plugin link plugins/knowledge  # registers the plugin with Tern
tern plugin list                    # knowledge should show as ready
```

To update, `git pull`, run `scripts/build.sh` again, then `tern plugin reload knowledge`.

No environment variables or accounts are needed. The only setting is the vault folder, which the plugin stores in
its own Tern plugin data.

## Usage

1. Open a Knowledge block:
   - **Command palette › Open Knowledge** (default chord <kbd>⌘</kbd><kbd>⌥</kbd><kbd>K</kbd> when your key preset leaves it free), or
   - with **Settings › General › New tabs and splits open = Ask every time**, press <kbd>⌘</kbd><kbd>T</kbd> and pick **Knowledge**.
2. Paste the path of your vault folder, or press **Choose…**.
3. Pick a note from the tree, or search with <kbd>/</kbd>.

| Key | Action |
| --- | --- |
| <kbd>/</kbd> | Search notes, tags and aliases |
| <kbd>⌘</kbd><kbd>S</kbd> | Save the open note |
| <kbd>Esc</kbd> | Clear search, close overlays, then close the note (never the tab) |
| <kbd>N</kbd> | Graph: toggle **All notes / Neighborhood** |
| <kbd>Enter</kbd> | Graph: open the selected note |

**In the graph,** click once to give the page the pointer (Tern focuses web views on the first click). Then drag
empty space to orbit, scroll to zoom, drag a note to pull it and its links, and click a note to open it. **Fit**
recentres the camera.

**Privacy rules the plugin enforces:**

- External links open only for `http`, `https` and `mailto`.
- Remote and `file:` images in notes show as chips and are never fetched.
- Paths resolve inside the vault: `..` and symlinks that lead outside it are refused.
- Hidden folders such as `.obsidian/` are skipped.

## Available Scripts

| Script | Description |
| --- | --- |
| `scripts/build.sh` | Release build of the helper into `plugins/knowledge/bin/` |
| `scripts/check.sh` | fmt, clippy `-D warnings`, Rust and Luau tests, graph page tests, policy checks, `luau-lsp` when installed |

## Testing

```bash
scripts/check.sh                        # everything CI runs
cargo test --workspace                  # Rust helper and the Luau harness
node --test tests/web/*.test.js         # graph page modules
```

The helper tests run on synthetic vaults in temporary folders and never touch a real vault. The Luau harness drives
`host.luau` and `window.luau` through a mocked Tern API, including the link bridge.

## Limitations

- Tern 0.9.51 has no public API for adding plugin blocks to the **+** hover strip; use the palette or the new-tab chooser.
- The graph page cannot read Tern's theme tokens, so it paints its own light or dark palette.
- Creating and renaming notes is not supported yet.

## Contributing

1. Fork the repository and create a branch: `git checkout -b feat/your-change`.
2. Keep `scripts/check.sh` green and add a test with every behaviour change.
3. Commit with Conventional Commits: `feat(scope): subject`, `fix(scope): subject`.
4. Open a pull request against `main`.

## License

[MIT](LICENSE). See [NOTICE](NOTICE) for attribution of ported code and third-party licenses.
