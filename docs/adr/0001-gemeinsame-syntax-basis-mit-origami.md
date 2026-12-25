# ADR-0001: Gemeinsame Syntax-Basis mit origami

- Status: akzeptiert

## Kontext
kirigami (Linter) und origami (Formatter) lesen dieselben Sprachen: ABAP und die CDS-Familie (DDLS, DDLX, DCL, BDEF, SRVD). Beide brauchen dafür dieselben Grundlagen: Quelltext dekodieren, Zeilen und Spalten berechnen und die Quelle verlustfrei in Tokens und Kommentare zerlegen. Gerade der Lexer ist die kniffligste Stelle (Kommentarformen, String-Templates, Pragmas, opake Blöcke wie AMDP, `EXEC SQL` und Makros).

Darüber gehen die Werkzeuge getrennte Wege:
- kirigami braucht für Ergebnisgleichheit mit abaplint (PRD G1) einen vollständigen, fehlertoleranten Syntaxbaum jeder Anweisung und eine semantische Analyse.
- origami verschränkt Parsing und Layout, erlaubt unvollständiges Verständnis und markiert Tokens für den Drucker (zum Beispiel, ob ein Token neu geschrieben oder angeklebt werden darf).

Beide Lexer liefern auf dem öffentlichen Korpus (`corpus/manifest.toml`) dieselben Tokens und Kommentare.

## Entscheidung
1. Das Crate `abap-syntax` im kirigami-Workspace enthält die gemeinsamen Grundlagen: `SourceText`, `LineIndex`, `Span`, die Lexer `abap::lex` und `cds::lex` mit ihren Tokenarten, `pragma` und die Diagnose-Grundtypen. Es wird auf crates.io veröffentlicht, und origami bindet es von dort ein.
2. `abap-syntax` hat eine eigene Versionslinie (release-please-Komponente `abap-syntax`, Tag `abap-syntax-vX.Y.Z`, eigener Workflow `release-abap-syntax.yml`). Es bekommt nur dann eine neue Version, wenn sich das Crate selbst ändert. Die Regeln für Stabilität stehen in DESIGN.md Kap. 2.2; der CI-Job `semver` prüft sie.
3. Die API bleibt klein und werkzeugneutral. Was nur ein Werkzeug braucht, bleibt dort: origami behält sein eigenes Tokenmodell, seine Trivia-Liste und seine Diagnose-Codes und baut sie in einem Adapter aus `Lexed`. kirigami baut seinen Parser mit verlustfreiem Syntaxbaum (CST) in `kirigami-parser`.
4. Ob origami später ebenfalls auf den CST umsteigt, wird getrennt entschieden.

## Alternativen
- Gemeinsames Crate in eigenem Repo: sauber getrennt, aber ein drittes Repo mit eigener CI und eigenem Release.
- Auch `origami_syntax` (Diagnose, Trivia, Token-Markierungen des Formatters) übernehmen: größte Einsparung, aber Formatter-Details in der gemeinsamen API, sodass jede Änderung beide Werkzeuge trifft.
- Kopien in beiden Repos mit einem Abgleich in der CI: keine Release-Kopplung, aber jeder Lexer-Fix muss doppelt landen.
- kirigami hängt direkt von den origami-Crates ab: kirigami erbt den layoutgekoppelten Parser und die Release-Kopplung.

## Konsequenzen
- origami hängt für die Syntax-Grundlagen von Releases aus dem kirigami-Repo ab. Ein Lexer-Fix für origami braucht ein Release von `abap-syntax`.
- Ein Release-PR, der `abap-syntax` hebt, veröffentlicht es auf crates.io; eine veröffentlichte Version lässt sich nicht zurücknehmen.
- Änderungen an `abap-syntax`, die Tokengrenzen verschieben, müssen mit origami abgestimmt werden, weil dessen Selbstprüfung auf den Tokens beruht.
