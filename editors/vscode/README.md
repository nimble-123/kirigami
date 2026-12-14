# kirigami for VS Code

[kirigami](https://github.com/nimble-123/kirigami) is a fast linter for ABAP and the CDS family (DDLS, DDLX, DCL, BDEF, SRVD) in the abapGit format, in the spirit of [abaplint](https://abaplint.org).

- Findings while you type, for every file of the workspace
- Quick fixes from the rules, and "Fix all" (`source.fixAll.kirigami`)
- Configuration in `kirigami.toml`; `kirigami import` translates an existing `abaplint.json`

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

- **kirigami: Restart Server**
- **kirigami: Show Output**

License: MIT.
