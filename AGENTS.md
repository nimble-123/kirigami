# Hinweise für KI-Agenten

kirigami wird weitgehend mit KI-Agenten entwickelt. Bevor du etwas änderst:

1. Lies [PRD.md](PRD.md) (was und warum), [ARCHITECTURE.md](ARCHITECTURE.md) (arc42) und [DESIGN.md](DESIGN.md) (wie).
2. Arbeite spezifikationsgetrieben mit OpenSpec: jede Änderung beginnt als Change unter `openspec/changes/<name>/` (`proposal.md`, `design.md`, `tasks.md`, Delta-Specs). `openspec/specs/` ist die Wahrheit über das Verhalten.
3. Architekturentscheidungen gehören als ADR nach `docs/adr/` und werden in ARCHITECTURE.md Kap. 9 verlinkt.
4. Diagramme werden ausschließlich mit dem [diagram-design Skill](https://github.com/cathrynlavery/diagram-design) erstellt und unter `docs/diagrams/` abgelegt.
5. Dokumentation ist auf Deutsch.
