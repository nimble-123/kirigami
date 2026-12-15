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
4. Jedes Issue trägt genau ein `type:`-Label und mindestens ein `area:`-Label:
   - `type:feature`, `type:bug`, `type:rule` (neue oder geänderte Lint-Regel), `type:docs`, `type:chore`, `type:perf`
   - `area:syntax`, `area:parser`, `area:semantic`, `area:rules`, `area:engine`, `area:cli`, `area:lsp`, `area:mcp`, `area:vscode`, `area:ci`, `area:site`
   - zusätzlich `parity` für bewusste oder gefundene Abweichungen zu abaplint und `needs-decision`, wenn Nils entscheiden muss
5. Meilensteine: M0 Fundament, M1 Parser, M2 Engine und erste Regeln, M3 Integrationen, M4 Parität und Performance.

## Konventionen
- Diagramme ausschließlich mit dem [diagram-design Skill](https://github.com/cathrynlavery/diagram-design), abgelegt unter `docs/diagrams/`.
- Spezifikation und Dokumentation (PRD, ARCHITECTURE, DESIGN, ADRs, `docs/`) auf Deutsch.
- README, Commit-Nachrichten, PR-Titel und PR-Beschreibungen auf Englisch, wie in origami (siehe [CONTRIBUTING.md](CONTRIBUTING.md)).
- Squash-Merge mit ausdrücklich gesetzter Commit-Nachricht: Titel ist der PR-Titel mit `(#<Nummer>)`, der Text die PR-Beschreibung als lesbarer Klartext, ohne den Attributionsblock (HTML-Kommentar und kursive „Requested by“-Zeile) und ohne Markdown-Links. Die PR-Beschreibung selbst bleibt unverändert.
