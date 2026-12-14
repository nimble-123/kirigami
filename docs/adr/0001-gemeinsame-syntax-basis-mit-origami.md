# ADR-0001: Gemeinsame Syntax-Basis mit origami

- Status: vorgeschlagen
- Datum: 2026-12-14

## Kontext
kirigami und origami verarbeiten beide ABAP und CDS. Nils sieht perspektivisch ein gemeinsames Crate als sinnvollsten Weg (Grilling Q3).

Stand origami 0.8.1 (Workspace, Rust 2024, MSRV 1.100):
- `origami_syntax`: sprachneutrale Grundbausteine: `SourceText`, `LineIndex`, `Token`/`TokenStream`, `Trivia` (Kommentare), `Diagnostic`/`Severity`/`Code`, Token-Vergleich. Rund 1.000 Zeilen.
- `origami_abap`: ABAP-Lexer, Strukturpass (Anweisungen, Klammern, Blockpaare, Fehler E002 bis E004) und Statement-Parser, die direkt Layout-Dokumente (`Doc`) erzeugen. Unbekannte Anweisungen fallen auf ein generisches Layout zurück (W003). Rund 10.500 Zeilen.
- `origami_cds`: CDS-Familie (DDLS, DDLX, DCL, BDEF, SRVD). Rund 2.200 Zeilen.
- Es gibt keinen vollständigen Syntaxbaum: Parsing und Layout sind verschränkt, und unvollständiges Verständnis ist ausdrücklich erlaubt.

Ein Linter mit Ergebnisgleichheit zu abaplint (PRD G1) braucht dagegen einen vollständigen, fehlertoleranten Syntaxbaum jeder Anweisung und darauf eine semantische Analyse.

## Entscheidung (Vorschlag)
1. Lexer, Quelltext-, Token-, Trivia- und Diagnose-Primitive werden in ein eigenes, von beiden Projekten genutztes Crate überführt (Arbeitstitel `abap-syntax`). Ausgangspunkt sind `origami_syntax` und der Lexer aus `origami_abap`.
2. kirigami baut darauf einen eigenen vollständigen Parser mit verlustfreiem Syntaxbaum (CST). Der origami-Parser wird nicht wiederverwendet, weil er an das Layout gekoppelt ist.
3. Ob origami später ebenfalls auf den CST umsteigt, wird getrennt entschieden.

## Alternativen
- kirigami hängt direkt von den origami-Crates ab: schnell, aber kirigami erbt den layoutgekoppelten Parser und die Release-Kopplung.
- Komplett eigener Lexer: unabhängig, aber doppelte Arbeit an der kniffligsten Stelle (Kommentare, String-Templates, Pragmas).

## Konsequenzen
- Wo das gemeinsame Crate liegt (eigenes Repo, origami-Workspace oder kirigami-Workspace), ist noch offen.
- Änderungen am gemeinsamen Crate müssen mit beiden Projekten abgestimmt und versioniert werden.
