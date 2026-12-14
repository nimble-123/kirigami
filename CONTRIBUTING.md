# Mitarbeit an kirigami

Lies zuerst [AGENTS.md](AGENTS.md); die Regeln dort gelten für Menschen und Agenten gleichermaßen.

## Ablauf

1. Jede Arbeit beginnt mit einem Issue (Vorlagen: Fehler, Abweichung zu abaplint, Regel, Funktion), mit genau einem `type:`-Label, mindestens einem `area:`-Label und einem Meilenstein.
2. Ein Branch je Issue, ein PR je Branch. Der PR schließt sein Issue (`Closes #123`).
3. Ändert sich Verhalten oder Struktur, pflegt derselbe PR [PRD.md](PRD.md), [ARCHITECTURE.md](ARCHITECTURE.md) und [DESIGN.md](DESIGN.md) mit.
4. PRs werden per Squash gemergt, sobald die CI grün ist.

## PR-Titel

Der Titel wird zum Commit auf `main` und speist release-please. Er ist ein [Conventional Commit](https://www.conventionalcommits.org/de/): `typ(scope): was sich ändert`, im Imperativ.

| Typ | Wann | Im Changelog |
|---|---|---|
| `feat` | Neue Funktion oder Regel | ja |
| `fix` | Fehlerbehebung, auch falsche Befunde | ja |
| `perf` | Schneller, ohne Verhaltensänderung | ja |
| `refactor`, `test`, `docs`, `build`, `ci`, `chore` | Alles andere | nein |

Scopes: `syntax`, `parser`, `semantic`, `rules`, `engine`, `cli`, `lsp`, `mcp`, `vscode`, `action`, `xtask`, `prd`, `arch`, `design`, `adr`, `agents`, `release`, `deps`, `deps-dev`, `main`. Ein Breaking Change bekommt ein `!` nach dem Scope.

## Kundencode

Kein Kundencode im Repo, auch nicht in Issues oder Fixtures. Beispiele sind selbst geschrieben oder stammen aus öffentlichen Repos mit klarer Lizenz.
