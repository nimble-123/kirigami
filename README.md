<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-lockup-dark.svg">
    <img src="docs/assets/logo-lockup.svg" alt="kirigami" height="72">
  </picture>
</h1>

Ein Linter für ABAP, geschrieben in Rust. Das Geschwisterprojekt zu [origami](https://github.com/nimble-123/origami): origami faltet den Code in Form, kirigami schneidet die Problemstellen heraus.

> Status: Engine, erste Regeln und Integrationen. `kirigami` prüft abapGit-Repos mit Profilen und `kirigami.toml`, gibt Befunde im Terminal, als JSON, SARIF, GitHub-Annotationen oder für Agenten aus, korrigiert mit `kirigami fix` und übernimmt eine `abaplint.json` mit `kirigami import`. Dazu Language Server mit VS Code Extension, MCP-Server und GitHub Action. Die Regeln stehen in [docs/rules/](docs/rules/README.md).

## Nutzung

```sh
kirigami                        # aktuelles Verzeichnis mit kirigami.toml oder Profil recommended
kirigami src/ --format compact  # eine Zeile je Befund
kirigami --format sarif > kirigami.sarif
kirigami --format agent         # kompakt mit nächstem Schritt, für KI-Agenten
kirigami fix                    # sichere Fixes anwenden
kirigami fix --diff             # nur zeigen, was sich ändern würde
kirigami import abaplint.json   # kirigami.toml aus einer vorhandenen abaplint.json
kirigami --lsp                  # Language Server über stdio (für Editoren)
kirigami --mcp                  # MCP-Server über stdio (für KI-Agenten)
kirigami rules                  # alle Regeln mit Gruppe, Schweregrad und Profilen
kirigami rules line_length      # Doku und Standardkonfiguration einer Regel
```

```toml
# kirigami.toml
extends = "clean"               # recommended | clean | all
exclude = ["src/generated/"]

[rules.line_length]
length = 100
severity = "warning"
```

## Editor

Die VS Code Extension ([editors/vscode](editors/vscode/README.md)) bringt das Binary mit und zeigt Befunde beim Tippen, Quickfixes und „Fix all“ (`source.fixAll.kirigami`).

## GitHub Action

```yaml
- uses: nimble-123/kirigami@v0.1.0
  with:
    paths: src
    sarif: kirigami.sarif      # optional, für Code Scanning
    fail-on: error             # error | warning | info | never
```

Befunde erscheinen als Annotationen im Pull Request.

## KI-Agenten

`kirigami --mcp` ist ein MCP-Server mit den Werkzeugen `check`, `fix`, `rules` und `rule`, etwa für Claude Code:

```sh
claude mcp add kirigami -- kirigami --mcp
```

## Entwicklung

Rust in der Version aus `rust-toolchain.toml` (rustup installiert sie automatisch).

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo xtask corpus fetch   # öffentlichen Korpus nach corpus/repos/ laden
cargo xtask corpus lex     # Lexer über den Korpus: verlustfrei, fehlerfrei, Zeit
cargo xtask corpus parse   # Parser über den Korpus: verlustfrei, ohne Syntaxfehler, Zeit
cargo xtask corpus lint    # alle Regeln über den Korpus: kein internal_error, Befunde und Zeit je Regel
cargo xtask corpus fix     # sichere Fixes über den Korpus: ein zweiter Lauf ändert nichts
```

## Dokumente

| Dokument | Inhalt |
|---|---|
| [PRD.md](PRD.md) | Product Requirements: Problem, Zielgruppen, Ziele, Anforderungen, Abgrenzung |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architektur nach arc42 |
| [DESIGN.md](DESIGN.md) | Technisches Design: Komponenten, Datenmodelle, Schnittstellen |
| [docs/adr/](docs/adr/) | Architekturentscheidungen (ADRs), referenziert aus arc42 Kap. 9 |
| [docs/diagrams/](docs/diagrams/) | Diagramme, alle mit dem diagram-design Skill erstellt |
| [docs/rules/](docs/rules/) | Regeln von kirigami mit Abweichungen zu abaplint, Regelkatalog (abaplint als Vorlage) |
| [docs/brand.md](docs/brand.md) | Logo: Bildidee, Dateien, Farben, Regeln |
| [AGENTS.md](AGENTS.md) | Regeln für KI-Agenten |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Ablauf, PR-Titel, Labels |
| [docs/releasing.md](docs/releasing.md) | Release-Ablauf, Kanäle und Secrets |
| [SECURITY.md](SECURITY.md) | Sicherheitslücken melden |

## Arbeitsweise

Spezifikationsgetrieben, siehe [AGENTS.md](AGENTS.md):

- **PRD.md** beschreibt Vision und Anforderungen. **ARCHITECTURE.md** und **DESIGN.md** beschreiben den Ist-Zustand (während des Aufbaus: den Soll-Zustand, gegen den entwickelt wird).
- Die Dokumente enthalten **keine Historie** und **kein Backlog**. Historie steht in den Git-Commits, Arbeit (Features, Bugs) in GitHub Issues, gebündelt in Meilensteinen.
- Jede Änderung, die Verhalten oder Struktur betrifft, pflegt PRD, ARCHITECTURE und DESIGN im selben PR mit.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
