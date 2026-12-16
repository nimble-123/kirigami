# kirigami for VS Code

[kirigami](https://github.com/nimble-123/kirigami) is a fast linter for ABAP and the CDS family (DDLS, DDLX, DCL, BDEF, SRVD) in the abapGit format, in the spirit of [abaplint](https://abaplint.org).

- Findings while you type, for every file of the workspace
- Quick fixes from the rules, and "Fix all" (`source.fixAll.kirigami`)
- Configuration in `kirigami.toml`; `kirigami import` translates an existing `abaplint.json`
- A status bar item with the kirigami logo and the active file's findings; a click opens the Problems panel, the hover shows the server version, findings, configuration and profile, the binary in use, and links to lint the workspace, restart the server or show its output
- **kirigami: Lint Workspace** checks every file of the workspace, not only the open ones, on demand

The extension ships the `kirigami` binary for its platform. To use another one, set `kirigami.path`.

Fix all on save:

```json
"editor.codeActionsOnSave": { "source.fixAll.kirigami": "explicit" }
```

## Settings

| Setting | Meaning |
|---|---|
| `kirigami.path` | Path to a `kirigami` binary; empty for the bundled one, else `kirigami` from `PATH` |
| `kirigami.trace.server` | Trace the language server protocol (`off`, `messages`, `verbose`) |

## Commands

- **kirigami: Lint Workspace** (all files, findings in the Problems panel; afterwards a change of `kirigami.toml` checks all files again)
- **kirigami: Show Problems**
- **kirigami: Restart Server**
- **kirigami: Show Output**
- **kirigami: Open Configuration** (the `kirigami.toml` in use)

The hover of the status bar item opens after `workbench.hover.delay` (VS Code's setting for all workbench hovers; 1500 ms on macOS, 500 ms elsewhere).

## Development

`npm test` runs the unit tests. `npm run test:e2e` starts VS Code with the extension and the binary in `bin/` (copy a `kirigami` build there first; on Linux without a display use `xvfb-run -a`).

`python3 scripts/icon-font.py` builds `images/kirigami-icons.woff`, the icon font with the logo for the status bar, from `docs/assets/logo-mono.svg`.

License: MIT.
