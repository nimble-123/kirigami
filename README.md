# kirigami

Ein Linter für ABAP, geschrieben in Rust. Das Geschwisterprojekt zu [origami](https://github.com/nimble-123/origami): origami faltet den Code in Form, kirigami schneidet die Problemstellen heraus.

> Status: Spezifikationsphase. Es gibt noch keinen Code. Was der Linter können soll, wird gerade in einer Grilling-Session geklärt (siehe [docs/grilling/](docs/grilling/)).

## Dokumente

| Dokument | Inhalt |
|---|---|
| [PRD.md](PRD.md) | Product Requirements: Problem, Zielgruppen, Ziele, Anforderungen, Abgrenzung |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architektur nach arc42 |
| [DESIGN.md](DESIGN.md) | Technisches Design: Komponenten, Datenmodelle, Schnittstellen |
| [openspec/](openspec/) | OpenSpec: `specs/` als Wahrheit über das Verhalten, `changes/` für Änderungsvorschläge |
| [docs/adr/](docs/adr/) | Architekturentscheidungen (ADRs), referenziert aus arc42 Kap. 9 |
| [docs/diagrams/](docs/diagrams/) | Diagramme, alle mit dem diagram-design Skill erstellt |
| [docs/rules/](docs/rules/) | Regelkatalog (abaplint als Vorlage) |
| [AGENTS.md](AGENTS.md) | Hinweise für KI-Agenten |

## Arbeitsweise

1. Anforderungen entstehen im PRD und werden als Requirements mit Szenarien in `openspec/specs/<domain>/spec.md` festgehalten.
2. Jede Änderung beginnt als OpenSpec-Change (`openspec/changes/<name>/` mit `proposal.md`, `design.md`, `tasks.md`, Delta-Specs).
3. Architekturentscheidungen landen als ADR in `docs/adr/` und werden in ARCHITECTURE.md Kap. 9 verlinkt.
4. Diagramme werden ausschließlich mit dem diagram-design Skill erzeugt und unter `docs/diagrams/` abgelegt.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
