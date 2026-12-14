# Technisches Design: kirigami

Ergänzt [ARCHITECTURE.md](ARCHITECTURE.md) um Details auf Code-Ebene. Änderungsspezifische Designs liegen in `openspec/changes/<name>/design.md`; dieses Dokument beschreibt den Gesamtstand.

> Status: Gerüst. Inhalte folgen aus der Grilling-Session.

## 1. Überblick
**[OFFEN]**

## 2. Projektstruktur
**[OFFEN]** Cargo-Workspace und Crates, siehe ARCHITECTURE.md Kap. 5.

## 3. Lexer
**[OFFEN]** Token-Modell, Umgang mit Kommentaren (`*` in Spalte 1, `"`), Stringliteralen, String-Templates, Pragmas.

## 4. Parser und Syntaxbaum
**[OFFEN]** Parser-Ansatz, Fehlertoleranz, Baumdarstellung (z. B. rowan-artiger lossless CST).

## 5. Semantische Analyse
**[OFFEN]** Ob und in welchem Umfang (Symboltabellen, Typauflösung, objektübergreifende Analyse).

## 6. Regel-Engine
Vorgabe (Q4): eine Datei pro Regel, eine Engine, die die Regeln ausführt.

Vorschlag zur Umsetzung nach Rust Best Practices:
- Regeln werden **zur Compile-Zeit** eingebunden, nicht zur Laufzeit geladen. Laufzeit-Plugins (dynamische Bibliotheken) sind in Rust wegen fehlender stabiler ABI unhandlich und kosten Performance; WASM-Plugins wären möglich, aber langsamer.
- Jede Regel ist ein Modul `rules/<regel_id>.rs` mit einer Struktur, die einen `Rule`-Trait implementiert, plus Metadaten (ID, Kategorie, Standard-Schweregrad, Optionen, Doku, Bezug zur abaplint-Regel).
- Die Registrierung erfolgt automatisch (z. B. per Build-Script, das `rules/` einliest, oder per Makro), sodass eine neue Regel nur eine neue Datei plus Fixtures braucht.
- Die Engine läuft einmal über den Syntaxbaum und ruft nur die Regeln auf, die sich für den jeweiligen Knotentyp angemeldet haben (Visitor statt n Durchläufe). Dateien werden parallel verarbeitet.
- Fixtures je Regel unter `rules/<regel_id>/` oder `tests/fixtures/<regel_id>/` mit Snapshot-Tests.

**[OFFEN]** Bestätigung durch Nils, Details.

## 7. Diagnosen und Fixes
**[OFFEN]** Datenmodell der Diagnose, Fix-Vorschläge, Anwendung von Fixes.

## 8. Konfiguration
**[OFFEN]** Dateiname, Format, Vererbung, Regel-Optionen, Unterdrückungen.

## 9. Ausgabe
**[OFFEN]** Reporter-Trait, Formate.

## 10. CLI
**[OFFEN]** Befehle, Exit-Codes.

## 11. Tests
**[OFFEN]** Unit-, Snapshot- und Korpus-Tests, Benchmarks.
