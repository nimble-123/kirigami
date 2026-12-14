# Hinweise für KI-Agenten

kirigami wird weitgehend mit KI-Agenten entwickelt. Diese Regeln gelten für jede Änderung.

## Dokumente
- [PRD.md](PRD.md): Vision, Ziele, Anforderungen (FR-xx, NFR-xx). Blickt nach vorn.
- [ARCHITECTURE.md](ARCHITECTURE.md) (arc42) und [DESIGN.md](DESIGN.md): beschreiben den **Ist-Zustand**. Während des Aufbaus beschreiben sie den Soll-Zustand, gegen den entwickelt wird.
- Die Dokumente enthalten **keine Historie** (kein „früher“, „geändert am“, Changelog) und **kein Backlog** (keine To-dos, keine geplanten Features). Historie steht in den Git-Commits, Arbeit in GitHub Issues.
- Architekturentscheidungen stehen als ADR in `docs/adr/` und sind in ARCHITECTURE.md Kap. 9 verlinkt. Ein ADR beschreibt eine geltende Entscheidung; wird sie ersetzt, wird das ADR angepasst oder gelöscht.

## Arbeit
1. Jede Arbeit beginnt mit einem GitHub Issue, gebündelt in einem Meilenstein.
2. Ein PR schließt sein Issue und pflegt PRD, ARCHITECTURE und DESIGN mit, wenn sich Verhalten oder Struktur ändert.
3. Issues und Tests verweisen auf die IDs aus dem PRD (z. B. FR-05).

## Konventionen
- Diagramme ausschließlich mit dem [diagram-design Skill](https://github.com/cathrynlavery/diagram-design), abgelegt unter `docs/diagrams/`.
- Dokumentation auf Deutsch.
