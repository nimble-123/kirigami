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
Grundsatz (Q11): Kundencode wird nie eingecheckt und nie veröffentlicht. Alles im Repo ist öffentlicher Code mit klarer Lizenz oder selbst geschrieben.

### 11.1 Wie abaplint testet (Vorbild)
- Rund 800 Unit-Test-Dateien in `packages/core/test` (ABAP, CDS, BDEF, DDL, Regeln) mit kurzen, eingebetteten ABAP-Schnipseln je Fall.
- Ein Regressionslauf (`.github/regression/run.js`) prüft etwa 70 öffentliche ABAP-Repos (abapGit, abap2UI5, abap2xlsx, open-abap, ABAP-Logger, SAP/abap-file-formats u. a.) jeweils mit deren eigener `abaplint.json`, vorher und nachher, und kommentiert die Unterschiede im PR.

### 11.2 Ebenen in kirigami
1. **Regel-Fixtures:** pro Regel kleine, selbst geschriebene Positiv- und Negativbeispiele mit Snapshot der erwarteten Befunde. abaplint steht unter MIT; seine Testfälle dürfen als Inspiration oder mit Quellenangabe übernommen werden.
2. **Öffentlicher Korpus:** ein Manifest mit gepinnten Commits und SPDX-Lizenz je Repo, wie `corpus/manifest.toml` in origami (`cargo xtask corpus fetch`, nie eingecheckt). Start mit den 8 origami-Repos (u. a. abapGit, SAP-samples/abap-platform-refscen-flight, abap-cheat-sheets, open-abap, abap2xlsx), ergänzt um SAP-samples (RAP, CDS) und Repos aus abaplints Regressionsliste. Kandidaten: [docs/testing/corpus.md](docs/testing/corpus.md).
3. **Paritätstest gegen abaplint (G1):** über denselben öffentlichen Korpus laufen eine gepinnte abaplint-Version und kirigami mit äquivalentem Profil; die Befunde werden normalisiert und verglichen. Viele Repos der abaplint-Liste bringen eine eigene `abaplint.json` mit, das testet zugleich den Import-Befehl (FR-04a).
4. **Privater Korpus:** Nils' Kundencode (RAP und Legacy, je 20.000 bis 50.000 Zeilen) bleibt lokal. Ein Befehl wie `cargo xtask corpus --path <ordner>` führt Parität und Benchmarks darauf aus; Ergebnisse werden nur als anonymisierte Kennzahlen festgehalten.
5. **Fuzzing und Stabilität:** wie origami (`fuzz/`), damit der Parser bei beliebiger Eingabe nicht abstürzt (NFR-06).
