<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-lockup-dark.svg">
    <img src="docs/assets/logo-lockup.svg" alt="kirigami" height="72">
  </picture>
</h1>

Ein Linter für ABAP, geschrieben in Rust. Das Geschwisterprojekt zu [origami](https://github.com/nimble-123/origami): origami faltet den Code in Form, kirigami schneidet die Problemstellen heraus.

> Status: Fundament. Der Workspace enthält die Syntax-Basis `abap-syntax` mit verlustfreien Lexern für ABAP und die CDS-Familie und ein Gerüst des Binarys `kirigami`.

## Entwicklung

Rust in der Version aus `rust-toolchain.toml` (rustup installiert sie automatisch).

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo xtask corpus fetch   # öffentlichen Korpus nach corpus/repos/ laden
cargo xtask corpus lex     # Lexer über den Korpus: verlustfrei, fehlerfrei, Zeit
```

## Dokumente

| Dokument | Inhalt |
|---|---|
| [PRD.md](PRD.md) | Product Requirements: Problem, Zielgruppen, Ziele, Anforderungen, Abgrenzung |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architektur nach arc42 |
| [DESIGN.md](DESIGN.md) | Technisches Design: Komponenten, Datenmodelle, Schnittstellen |
| [docs/adr/](docs/adr/) | Architekturentscheidungen (ADRs), referenziert aus arc42 Kap. 9 |
| [docs/diagrams/](docs/diagrams/) | Diagramme, alle mit dem diagram-design Skill erstellt |
| [docs/rules/](docs/rules/) | Regelkatalog (abaplint als Vorlage) |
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
