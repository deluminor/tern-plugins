# Knowledge: internals

Technical notes for the Knowledge plugin. For installation and everyday use, see the [README](../README.md).

Block kind: `knowledge.knowledge`. Everything stays on this machine: the plugin opens no listener and makes no
network request, and `scripts/check.sh` fails if the helper ever depends on a network crate.

## Entry points (Tern 0.9.51)

| Entry | How | Notes |
| --- | --- | --- |
| Palette command | Command palette › **Open Knowledge**, default chord ⌘⌥K | Opens `cx.layout:new_tab({block = "knowledge.knowledge"})`. Tern drops the chord when the active key preset already binds it; the palette row always works |
| New-tab chooser | Settings › General › New tabs and splits open = **Ask every time**, then ⌘T | The chooser lists the blocks plugins add (`palette = true`) |
| Palette row (built in) | "New Knowledge block" | Opens beside the focused pane |
| **+** hover strip | Not available | Tern has no manifest key or API for it yet (hook U-A below) |

The plugin registers no `tern.override`, injects no global CSS and patches nothing.

## Architecture

| Layer | Files | Role |
| --- | --- | --- |
| Host half | `plugins/knowledge/host.luau`, `src/bridge.luau`, `src/effects.luau`, `src/panes.luau` | Starts one helper per Tern host, routes block events to it, applies the view patches and effects it returns |
| Window half | `plugins/knowledge/window.luau`, `src/link.luau` | Reads the Reduce Motion preference, claims `tern-knowledge:` links from the graph page |
| Helper | `crates/knowledge-helper` | JSON-lines protocol over stdio; owns vault state, Markdown rendering, drafts, graph layout and the views |
| Graph page | `plugins/knowledge/web` | Static WebGL2 page in a Tern `web` node; plain classic scripts on `globalThis.KG`, no dependencies |

### Helper modules

- `engine/`: vault connection, scan with limits, frontmatter and properties, link resolution, file watcher with a
  polling fallback, revision-checked atomic writes, path safety (no escape through `..` or symlinks).
- `markdown/`: Obsidian-flavoured Markdown (callouts, highlights, tags, embeds, tasks) rendered into Tern view nodes.
- `graph/`: projection of notes and links, 3D force layout (Barnes–Hut), the page files and URL state.
- `app/`, `view/`: per-pane state (tree, note, drafts, search field, layout) and the view tree built from it.
- `protocol/`: wire types, request routing, background jobs, render and patch diffing.

### Graph page

- The helper installs the page assets into `<plugin data>/graph/` and writes each layout as
  `data-<run>-<pane>-<version>.js`. The page URL carries the data file, the selected note and the scope in its hash,
  so selecting a note changes the hash and never reloads the page.
- Notes and links draw as two instanced WebGL2 calls with anti-aliasing in the fragment shader; labels draw on a
  2D canvas above. Frame buffers are reused, so a steady drag allocates nothing.
- The simulation (link springs, Barnes–Hut repulsion, centre pull) runs in the page, so dragging a note is live.
- A click on a note calls `window.open("tern-knowledge:open?p=<path>")`. The window half claims the link and types
  it into the block's pane between two private-use marks; the host collects that run and treats it as an action.
  Only percent-encoded ASCII passes, so the page cannot type a control key.

## Tern hooks this plugin would use

- **U-A, + strip registration.** A `[[blocks]] new_tab_button = true` manifest key that lists the block in the **+**
  hover strip, opening like `cx.layout:new_tab({block = kind})`.
- **U-B, chooser contract.** Documented guarantee that the new-tab chooser lists every Ready plugin block type with
  `palette ≠ false`.
- **U-G, page-to-block messages.** A `web` node event or `postMessage` to the block would replace the link bridge
  above, and access to theme tokens would let the graph page follow Tern's palette.

## Limits

| Limit | Value |
| --- | --- |
| Vault entries scanned | 50 000 |
| Vault bytes scanned | 128 MiB, 30 s |
| Note size | 2 MiB |
| Vault image shown | 6 MiB raster, 256 KiB SVG |
| External links | `http`, `https`, `mailto` only |
| Remote and `file:` images | shown as chips, never fetched |

## Measured

Release build, synthetic fixtures, Apple Silicon.

| Measure | Result | Target |
| --- | --- | --- |
| Cold scan, 5 000 notes | 193 ms | ≤ 2 s |
| Warm rescan, 5 000 notes | 18 ms | ≤ 300 ms |
| Layout 1 500 nodes / 12 000 links, 300 ticks | 555 ms | ≤ 1.5 s |
| Graph frame, 526 notes / 1 351 links, orbit drag | < 1 ms draw (Canvas 2D took 107 ms); frames at display rate | ≤ 16 ms |

## Manual checks

Automated tests cover the helper, the Luau halves (through `crates/luau-harness`) and the graph page modules. A few
things need a running Tern and a real pointer:

- light and dark themes;
- Reduce Motion: graph easing, note entrance and panel slides cut instead of animating;
- resizing across 120 columns keeps the selected note;
- graph: first click focuses the page, then orbit, note drag, wheel zoom and click-to-open;
- source editing: typing, selection, ⌃Z, ⌘S and IME input.
