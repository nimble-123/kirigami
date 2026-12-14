# kirigami

Ein Linter für ABAP, geschrieben in Rust. Das Geschwisterprojekt zu [origami](https://github.com/nimble-123/origami): origami faltet den Code in Form, kirigami schneidet die Problemstellen heraus.

> Status: Spezifikationsphase. Es gibt noch keinen Code. Was der Linter können soll, wird gerade in einer Grilling-Session geklärt (siehe [docs/grilling/](docs/grilling/)).

## Dokumente

| Dokument | Inhalt |
|---|---|
| [PRD.md](PRD.md) | Product Requirements: Problem, Zielgruppen, Ziele, Anforderungen, Abgrenzung |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architektur nach arc42 |
| [DESIGN.md](DESIGN.md) | Technisches Design: Komponenten, Datenmodelle, Schnittstellen |
| [docs/adr/](docs/adr/) | Architekturentscheidungen (ADRs), referenziert aus arc42 Kap. 9 |
| [docs/diagrams/](docs/diagrams/) | Diagramme, alle mit dem diagram-design Skill erstellt |
| [docs/rules/](docs/rules/) | Regelkatalog (abaplint als Vorlage) |
| [AGENTS.md](AGENTS.md) | Hinweise für KI-Agenten |

## Arbeitsweise

Spezifikationsgetrieben, siehe [AGENTS.md](AGENTS.md):

- **PRD.md** beschreibt Vision und Anforderungen. **ARCHITECTURE.md** und **DESIGN.md** beschreiben den Ist-Zustand (während des Aufbaus: den Soll-Zustand, gegen den entwickelt wird).
- Die Dokumente enthalten **keine Historie** und **kein Backlog**. Historie steht in den Git-Commits, Arbeit (Features, Bugs) in GitHub Issues, gebündelt in Meilensteinen.
- Jede Änderung, die Verhalten oder Struktur betrifft, pflegt PRD, ARCHITECTURE und DESIGN im selben PR mit.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
