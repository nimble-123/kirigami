<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-lockup-dark.svg">
    <img src="docs/assets/logo-lockup.svg" alt="kirigami" height="72">
  </picture>
</h1>

**Ein schneller Schnitt durch deinen ABAP-Code.**<br>
Ein Linter für ABAP und die CDS-Familie, geschrieben in Rust, mit den Regeln von abaplint als Vorlage. Das Geschwister von [origami](https://github.com/nimble-123/origami): origami faltet den Code in Form, kirigami schneidet die Problemstellen heraus.

[![CI](https://github.com/nimble-123/kirigami/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nimble-123/kirigami/actions/workflows/ci.yml)
[![Release: noch keins](https://img.shields.io/badge/release-noch%20keins-9A4F00)](#installation)
[![License: MIT](https://img.shields.io/badge/license-MIT-9A4F00)](#lizenz)
[![Rust 2024](https://img.shields.io/badge/Rust-2024-1A1B26?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![ABAP und CDS](https://img.shields.io/badge/ABAP%20%2B%20CDS-SAP__BASIS%207.50%20bis%208.16-1A1B26)](#unterstützte-dateien)
[![Regeln: 11](https://img.shields.io/badge/Regeln-11-9A4F00)](docs/rules/README.md)

[Warum kirigami](#warum-kirigami) · [Installation](#installation) · [Nutzung](#nutzung) · [Regeln](#regeln) · [Integrationen](#integrationen) · [So funktioniert es](#so-funktioniert-es) · [Dokumente](#dokumente) · [Lizenz](#lizenz)

</div>

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/check-demo-dark.svg">
  <img alt="kirigami src/ auf einer ABAP-Klasse: vier Befunde im Stil von rustc. implement_methods meldet die fehlende Methode reset, preferred_compare_operator das EQ, unreachable_code die Zuweisung nach RETURN und obsolete_statement das MOVE. Zu drei Befunden nennt eine help-Zeile den verfügbaren Fix. Am Ende: 2 errors, 2 warnings in 1 file." src="docs/assets/check-demo.svg" width="680">
</picture>

</div>

> [!NOTE]
> kirigami ist noch nicht veröffentlicht. Parser, Engine, die ersten Regeln und alle Integrationen stehen auf `main`; das erste Release 0.1.0 folgt nach dem Paritätstest gegen abaplint und der Performance-Baseline (Meilenstein M4). Bis dahin wird kirigami aus dem Quellcode gebaut.

## Warum kirigami

- **Schnell.** Der öffentliche Korpus mit 4.933 Dateien und 517.000 Zeilen ABAP und CDS läuft mit allen Regeln in rund 0,5 s durch, Start des Prozesses eingerechnet (Release-Build, 4 Kerne). Lexen, Parsen und Regeln laufen parallel je Datei.
- **Vertraute Regeln.** Regel-IDs, Optionen und Meldungen folgen abaplint, die Profile orientieren sich an [abaplint-clean-code](https://github.com/mbtools/abaplint-clean-code). Eine vorhandene `abaplint.json` übersetzt `kirigami import` in eine `kirigami.toml`. Wo kirigami bewusst abweicht, steht es in [docs/rules/](docs/rules/README.md#abweichungen-von-abaplint).
- **Ein vollständiger Syntaxbaum.** Ein verlustfreier, fehlertoleranter Parser für ABAP und die CDS-Familie (DDLS, DDLX, DCL, BDEF, SRVD) liefert jeder Regel den ganzen Baum. Eine Datei mit Syntaxfehler wird trotzdem geprüft; der Fehler ist ein Befund mit genauer Stelle.
- **Repariert, was sicher geht.** `kirigami fix` wendet die Fixes der Regeln an und ist idempotent: ein zweiter Lauf ändert nichts. `kirigami fix --diff` zeigt vorher, was sich ändern würde.
- **Überall dort, wo Code entsteht.** Terminal, VS Code über einen Language Server, GitHub Action mit Annotationen, SARIF für Code Scanning und ein MCP-Server für KI-Agenten, alles im selben Binary.

## Funktionen

| | |
| --- | --- |
| **ABAP** | Klassen, Interfaces, Reports, Funktionsgruppen, Dynpro-Ablauflogik; S/4HANA ab SAP_BASIS 7.50, Standard ABAP und ABAP Cloud. |
| **CDS und RAP** | Data Definitions, Metadata Extensions, Access Controls, Behavior Definitions und Service Definitions werden geparst und geprüft. |
| **Ausgaben** | `pretty` (wie rustc), `compact` (eine Zeile je Befund), `json`, `sarif`, `github` (Annotationen) und `agent` (kompakt mit nächstem Schritt). |
| **Konfiguration** | `kirigami.toml` mit Profilen `recommended`, `clean` und `all`, Optionen und Schweregrad je Regel, Ausschlüsse im gitignore-Stil; die `.gitignore` wird beachtet. |
| **Unterdrücken** | Pragmas und Pseudo-Kommentare wie bei abaplint. |
| **Abhängigkeiten** | SAP-Standardobjekte als Ordner oder Git-Repo in der `kirigami.toml`; ohne sie gilt Unbekanntes nicht als Fehler. |
| **Fixes** | `kirigami fix` auf der Kommandozeile, Quickfixes und „Fix all“ in VS Code, das Werkzeug `fix` im MCP-Server. |

## Installation

Noch gibt es kein Release. Bis 0.1.0 wird kirigami aus dem Repository gebaut, mit der Rust-Version aus `rust-toolchain.toml` (rustup installiert sie automatisch):

```sh
git clone https://github.com/nimble-123/kirigami
cd kirigami
cargo install --path crates/kirigami_cli    # installiert das Binary kirigami
```

Ab dem ersten Release kommen diese Wege dazu (vorbereitet in [docs/releasing.md](docs/releasing.md)):

```sh
brew install nimble-123/tap/kirigami   # macOS und Linux
cargo install abap-kirigami            # jede Plattform mit Rust
```

Dazu Binaries für macOS, Linux und Windows mit `.sha256` und SBOM auf der Release-Seite, und die VS Code Extension im Marketplace und bei Open VSX.

## Nutzung

```sh
kirigami                        # aktuelles Verzeichnis mit kirigami.toml oder Profil recommended
kirigami src/ --format compact  # eine Zeile je Befund
kirigami --format sarif > kirigami.sarif
kirigami --format agent         # kompakt mit nächstem Schritt, für KI-Agenten
kirigami fix                    # sichere Fixes anwenden
kirigami fix --diff             # nur zeigen, was sich ändern würde
kirigami import abaplint.json   # kirigami.toml aus einer vorhandenen abaplint.json
kirigami rules                  # alle Regeln mit Gruppe, Schweregrad und Profilen
kirigami rules line_length      # Doku und Standardkonfiguration einer Regel
cat zcl_foo.clas.abap | kirigami --stdin-filepath zcl_foo.clas.abap
```

Konfiguration, gesucht ab dem ersten Pfad nach oben:

```toml
# kirigami.toml
extends = "clean"               # recommended | clean | all
exclude = ["src/generated/"]

[rules.line_length]
length = 100
severity = "warning"
```

`kirigami fix --diff` auf der Klasse aus dem Bild oben:

```diff
 CLASS zcl_demo IMPLEMENTATION.
+  METHOD reset.
+    RETURN. " todo, implement method
+  ENDMETHOD.
   METHOD run.
     DATA lv_total TYPE i.
-    IF iv_count EQ 0.
+    IF iv_count = 0.
       RETURN.
       lv_total = 1.
     ENDIF.
-    MOVE iv_count TO lv_total.
+    lv_total = iv_count.
```

## Regeln

Elf Regeln aus allen Bereichen von abaplint, jede in einer eigenen Datei. Die vollständige Liste mit Profilen und Abweichungen steht in [docs/rules/README.md](docs/rules/README.md), der Katalog aller abaplint-Regeln als Vorlage in [docs/rules/abaplint-catalog.md](docs/rules/abaplint-catalog.md).

| Gruppe | Regeln |
| --- | --- |
| Syntax | `parser_error`, `cds_parser_error`, `bdef_parser_error`, `begin_end_names` (Fix), `implement_methods` (Fix) |
| Styleguide | `line_length`, `method_length`, `obsolete_statement` (Fix) |
| Whitespace | `sequential_blank` (Fix) |
| Sonstige | `preferred_compare_operator` (Fix), `unreachable_code` |

## Integrationen

<details>
<summary><strong>VS Code</strong></summary>

Die Extension in [editors/vscode](editors/vscode/README.md) bringt das Binary für ihre Plattform mit und startet `kirigami --lsp`. Befunde erscheinen beim Tippen, Quickfixes kommen aus den Regeln, „Fix all“ beim Speichern:

```json
"editor.codeActionsOnSave": { "source.fixAll.kirigami": "explicit" }
```

</details>

<details>
<summary><strong>GitHub Action</strong></summary>

```yaml
# .github/workflows/kirigami.yml
on: [pull_request]
permissions: { contents: read, security-events: write }
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: nimble-123/kirigami@v0.1.0   # ab dem ersten Release
        with:
          paths: src
          sarif: kirigami.sarif            # optional, für Code Scanning
          fail-on: error                   # error | warning | info | never
```

Befunde erscheinen als Annotationen im Pull Request. Optionen: [action.yml](action.yml).

</details>

<details>
<summary><strong>KI-Agenten</strong></summary>

```sh
claude mcp add kirigami -- kirigami --mcp
```

Der MCP-Server bietet `check` (Befunde für Dateien, Ordner oder Quelltext), `fix`, `rules` und `rule`. Ohne MCP liefert `--format agent` eine kompakte Ausgabe, die mit dem nächsten Schritt endet.

</details>

## So funktioniert es

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/ablauf-dark.svg">
    <img alt="Ablauf eines Lint-Laufs: Dateien und kirigami.toml finden, je Datei parallel lexen und parsen, eine Registry aller Objekte samt Abhängigkeiten aufbauen, die Regeln in einem Durchlauf je Baum anwenden, nach Pragmas, Pseudo-Kommentaren und Ausschlüssen filtern und ausgeben: Terminal, JSON, SARIF, LSP, MCP, Fixes." src="docs/assets/ablauf.svg" width="860">
  </picture>
</div>

- **Verlustfreier Lexer.** Jedes Byte der Eingabe ist ein Token oder Trivia (Leerraum, Kommentar). Daraus lässt sich die Datei exakt wiederherstellen, und Fixes ändern nur, was sie ändern sollen.
- **Fehlertoleranter Parser.** Eine Grammatiktabelle für ABAP, eigene Parser für die CDS-Dialekte; der Baum ist auch bei Syntaxfehlern vollständig.
- **Semantik.** abapGit-Dateinamen, Objekte und ihre Teile (etwa `locals_imp` einer Klasse) und ein Register aller Objekte im Projekt, damit Regeln über Dateien hinweg prüfen können.
- **Regeln zur Compile-Zeit.** Jede Regel ist eine Datei und wird beim Bauen registriert ([ADR 0002](docs/adr/0002-regeln-zur-compile-zeit.md)); Fixtures je Regel sichern Befunde und Fixes ab.
- **Geprüft am echten Code.** CI lässt Lexer, Parser, alle Regeln und alle Fixes über einen öffentlichen Korpus aus zehn Open-Source-Repos laufen: verlustfrei, ohne Absturz, ein zweiter Fix-Lauf ändert nichts. Dazu Fuzzing.

Die Bausteine im Einzelnen: [ARCHITECTURE.md](ARCHITECTURE.md) und [DESIGN.md](DESIGN.md).

## Unterstützte Dateien

| abapGit-Datei | Sprache |
|---|---|
| `*.clas.abap` (auch `locals_def`, `locals_imp`, `testclasses`, `macros`), `*.intf.abap` | ABAP |
| `*.prog.abap`, `*.fugr.*.abap` | ABAP (Reports, Funktionsgruppen) |
| `*.screen_<nr>.abap` | Dynpro-Ablauflogik |
| `*.ddls.asddls` | CDS Data Definitions |
| `*.ddlx.asddlxs` | Metadata Extensions |
| `*.dcls.asdcls` | Access Controls |
| `*.bdef.asbdef` | Behavior Definitions |
| `*.srvd.srvdsrv` | Service Definitions |

## Entwicklung

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo xtask corpus fetch   # öffentlichen Korpus nach corpus/repos/ laden
cargo xtask corpus lex     # Lexer über den Korpus: verlustfrei, fehlerfrei, Zeit
cargo xtask corpus parse   # Parser über den Korpus: verlustfrei, ohne Syntaxfehler, Zeit
cargo xtask corpus lint    # alle Regeln über den Korpus: kein internal_error, Befunde und Zeit je Regel
cargo xtask corpus fix     # sichere Fixes über den Korpus: ein zweiter Lauf ändert nichts
python3 docs/demo/build.py # Terminalbild im README neu erzeugen (nach cargo build --release)
```

Spezifikationsgetrieben, siehe [AGENTS.md](AGENTS.md): Jede Arbeit beginnt mit einem GitHub Issue in einem Meilenstein, und jeder PR pflegt PRD, ARCHITECTURE und DESIGN mit, wenn sich Verhalten oder Struktur ändert. Die Dokumente enthalten keine Historie und kein Backlog.

## Dokumente

| Dokument | Inhalt |
|---|---|
| [PRD.md](PRD.md) | Product Requirements: Problem, Zielgruppen, Ziele, Anforderungen, Abgrenzung |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architektur nach arc42 |
| [DESIGN.md](DESIGN.md) | Technisches Design: Komponenten, Datenmodelle, Schnittstellen |
| [docs/adr/](docs/adr/) | Architekturentscheidungen (ADRs), referenziert aus arc42 Kap. 9 |
| [docs/rules/](docs/rules/) | Regeln von kirigami mit Abweichungen zu abaplint, Regelkatalog (abaplint als Vorlage) |
| [docs/diagrams/](docs/diagrams/) | Diagramme, alle mit dem diagram-design Skill erstellt |
| [docs/testing/corpus.md](docs/testing/corpus.md) | Öffentlicher Test-Korpus |
| [docs/brand.md](docs/brand.md) | Logo: Bildidee, Dateien, Farben, Regeln |
| [docs/releasing.md](docs/releasing.md) | Release-Ablauf, Kanäle und Secrets |
| [AGENTS.md](AGENTS.md) | Regeln für KI-Agenten |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Ablauf, PR-Titel, Labels |
| [SECURITY.md](SECURITY.md) | Sicherheitslücken melden |

## Lizenz

MIT, siehe [LICENSE](LICENSE). Die Regeln folgen inhaltlich [abaplint](https://github.com/abaplint/abaplint) (MIT); der Code von kirigami ist eigenständig.
