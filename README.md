<div align="center">

# Knowledge for Tern

**Your Markdown vault as a Tern block: browse, edit, link and fly through it in 3D.**

Obsidian-style notes · backlinks · tasks · callouts · a live WebGL link graph · 100% local

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Tern](https://img.shields.io/badge/Tern-0.9.51%2B-6e56cf)
![Rust](https://img.shields.io/badge/helper-Rust-dea584)
![Luau](https://img.shields.io/badge/plugin-Luau-00a2ff)

</div>

---

Knowledge is a Tern plugin that opens any folder of Markdown notes, including an Obsidian
vault, as a block inside your terminal workspace. Read and edit notes, follow wikilinks and backlinks, tick tasks,
and explore the whole vault as an interactive 3D graph, all without leaving Tern.

It reads plain files on disk. Nothing is uploaded, indexed remotely or synced: the plugin opens no network
listener and makes no network request.

## Features

| | |
| --- | --- |
| **Vault browser** | File tree, search over titles, tags and aliases (`/`), live rescans when files change on disk |
| **Notes** | Rendered preview or raw source, frontmatter properties, callouts (click to fold), highlights, images, embeds |
| **Links** | `[[wikilinks]]` with aliases and `#heading` targets, Markdown links; outgoing links and backlinks under every note |
| **Tasks** | Checkboxes save straight to the file, including tasks inside embedded notes |
| **Safe editing** | Drafts survive switching notes; saves are revision-checked, so an outside edit is never silently overwritten |
| **3D graph** | WebGL2 force-directed graph: orbit, zoom, drag notes, click to open; the open note and its neighbours glow |
| **Layouts** | Wide (≥ 120 columns): tree │ note │ graph. Narrow: Tree / Note / Graph tabs |
| **Themes** | Follows Tern's light and dark tokens; respects Reduce Motion |

## Requirements

- **Tern 0.9.51** or newer
- **Rust** stable toolchain (`rustup`), to build the helper binary
- macOS is the tested platform. The helper is portable Rust, but the folder picker uses the macOS dialog.
- Node.js 18+ only if you want to run the graph page tests

## Install

```sh
git clone https://github.com/deluminor/tern-plugins.git
cd tern-plugins

scripts/build.sh                    # builds plugins/knowledge/bin/knowledge-helper
tern plugin link plugins/knowledge  # registers the plugin with Tern
tern plugin list                    # knowledge should show as Ready
```

After pulling updates, run `scripts/build.sh` again. A linked plugin picks up the new helper the next time a
Knowledge block starts, or immediately after `tern plugin reload knowledge`.

## Usage

1. Open a Knowledge block:
   - **Command palette › Open Knowledge** (default chord <kbd>⌘</kbd><kbd>⌥</kbd><kbd>K</kbd> when your key preset leaves it free), or
   - with **Settings › General › New tabs and splits open = Ask every time**, press <kbd>⌘</kbd><kbd>T</kbd> and pick **Knowledge**.
2. Paste the path of your vault folder, or press **Choose…**. Only that path is remembered (in the plugin's own data).
3. Pick a note from the tree or search with <kbd>/</kbd>.

### Keys

| Key | Action |
| --- | --- |
| <kbd>/</kbd> | Search notes, tags and aliases |
| <kbd>⌘</kbd><kbd>S</kbd> | Save the open note |
| <kbd>Esc</kbd> | Clear search, close overlays, then close the note (never the tab) |
| <kbd>N</kbd> | Graph: toggle **All notes / Neighborhood** |
| <kbd>Enter</kbd> | Graph: open the selected note |

### The graph

Click the graph once to give it the pointer (Tern focuses web views on the first click). Then:

- drag empty space to **orbit**, scroll to **zoom**;
- drag a note to **pull it** with its links: the simulation runs live and springs back;
- hover to see a note's name, **click to open it**;
- **Fit** recentres the camera; **All notes / Neighborhood** limits the graph to the open note's surroundings.

### What stays private

- External links open only for `http`, `https` and `mailto`.
- Remote and `file:` images in notes are shown as chips and **never fetched**.
- Paths are resolved inside the vault: symlinks and `..` that lead outside it are refused.
- Hidden folders such as `.obsidian/` are skipped.

## How it works

```
┌──────────────── Tern ────────────────┐
│  window.luau ── route `tern-knowledge:` links from the graph page
│      │
│  host.luau  ── block lifecycle, keys, effects
│      │ JSON lines over stdio
│      ▼
│  knowledge-helper (Rust)
│   ├─ engine/    scan, parse, links, watch, revision-safe writes
│   ├─ markdown/  Obsidian-flavoured Markdown → Tern view tree
│   ├─ graph/     projection, 3D layout, page data
│   └─ view/      tree, note, relations, toolbar, footer
│      │ writes <plugin data>/graph/
│      ▼
│  web/ graph page (WebGL2, plain JS, no dependencies)
└──────────────────────────────────────┘
```

- **Luau halves** (`plugins/knowledge/host.luau`, `window.luau`, `src/`) are thin: they start the helper, forward
  input and apply the view patches it sends back.
- **The helper** (`crates/knowledge-helper`) owns all state: vault scan, Markdown rendering, drafts, the graph
  layout. It is a single local binary with no network crates; CI checks that.
- **The graph page** (`plugins/knowledge/web`) is a static page in a Tern `web` node. The helper writes the graph
  data next to it, and selection travels in the URL hash, so selecting a note never reloads the page. Clicks come
  back to the plugin through a `tern-knowledge:` link that the window half claims.

More detail, including measured performance and the Tern hooks the plugin is waiting on: [docs/knowledge.md](docs/knowledge.md).

## Development

```sh
scripts/check.sh   # fmt, clippy -D warnings, Rust + Luau harness tests, graph page tests, policy checks
scripts/build.sh   # release build of the helper into the plugin folder
```

| Path | What |
| --- | --- |
| `plugins/knowledge/` | The Tern plugin package: manifest, Luau, styles, graph web page |
| `crates/knowledge-helper/` | Rust helper: engine, Markdown, graph, views, protocol |
| `crates/luau-harness/` | Runs the plugin's Luau against a mocked Tern API in `cargo test` |
| `tests/web/` | `node --test` suite for the graph page modules |

`luau-lsp` type checking runs too when both `luau-lsp` and `tern` are installed.

Contributions are welcome. Keep `scripts/check.sh` green and add a test with every behaviour change.

## Limitations

- Tern 0.9.51 has no public API for adding plugin blocks to the **+** hover strip; use the palette or the new-tab chooser.
- The graph page cannot read Tern's theme tokens, so it paints its own light or dark palette.
- Creating and renaming notes is not supported yet; edit existing notes or create files in your editor of choice.

## License

[MIT](LICENSE). See [NOTICE](NOTICE) for attribution of ported code and third-party licenses.
