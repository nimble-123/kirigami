# Product Requirements Document: kirigami

| | |
|---|---|
| Status | Entwurf, wird in der Grilling-Session gefüllt |
| Owner | Nils |
| Letzte Änderung | 2026-12-14 |

Markierung offener Punkte: **[OFFEN Qn]** verweist auf eine Frage in [docs/grilling/questions.md](docs/grilling/questions.md).

## 1. Problem und Motivation
kirigami löst dasselbe Problem wie [abaplint](https://github.com/abaplint/abaplint): statische Analyse von ABAP-Code außerhalb des SAP-Systems, lokal und in CI. abaplint ist in TypeScript geschrieben und entsprechend langsam. kirigami ist eine Alternative in Rust, die schneller ist. Es geht nicht darum, abaplint abzulösen, sondern eine gleichwertige, schnellere Option anzubieten.

Das Vorbild ist das Geschwisterprojekt [origami](https://github.com/nimble-123/origami): origami ist die Rust-Alternative zu ABAP Cleaner, deckt dessen Regeln ab (teils im eigenen Stil) und geht darüber hinaus, etwa mit CDS-Formatierung. kirigami soll im gleichen Sinne zu abaplint stehen. *(Q1)*

## 2. Zielgruppen und Personas
| Gruppe | Nutzung |
|---|---|
| ABAP-Entwickler:innen | In VS Code: Befunde und Quickfixes beim Tippen, `kirigami` und `kirigami fix` im Terminal |
| CI-Pipelines | GitHub Action, SARIF für Code Scanning, Exit-Code als Qualitätstor |
| KI-Agenten, die ABAP schreiben | MCP-Server und kompakte Agenten-Ausgabe |
| Teams, die von abaplint umsteigen | Import der vorhandenen `abaplint.json` |
*(Q14)*

## 3. Ziele und Nicht-Ziele
### Ziele
- **G1 Ergebnisgleichheit mit abaplint:** Dieselbe Codebasis, einmal mit abaplint und einem abaplint-Profil, einmal mit kirigami und der entsprechenden kirigami-Konfiguration geprüft, liefert inhaltlich dieselben Befunde. *(Q2)*
- **G2 Schneller als abaplint** durch eine native Rust-Implementierung. *(Q1)*
- **G3 Moderne Ausgabe:** Struktur und Darstellung der Befunde im Terminal werden neu gedacht, nach aktuellen Best Practices für Rust-CLIs. *(Q2)*
- **G4 Einfacher Umstieg:** Ein Import-Befehl übersetzt eine vorhandene `abaplint.json` in eine `kirigami.toml`. *(Q2)*
- **G5 Gleiche Lieferkette wie origami:** VS Code Extension, Versionierung mit release-please, GitHub-Workflows, Veröffentlichung auf crates.io. *(Q2)*
- **G6 Agentic-Development-tauglich:** kirigami wird weitgehend mit KI-Agenten entwickelt. Spezifikation (PRD, ARCHITECTURE, DESIGN), Issues, Tests und Projektstruktur müssen so klar sein, dass Agenten zuverlässig daran arbeiten können. *(Q2)*
### Nicht-Ziele
- abaplint abzulösen. kirigami ist eine Alternative. *(Q1)*
- abaplints Implementierung nachzubauen. abaplint ist nur Ideengeber für Prüfungen und Regeln; umgesetzt wird nach Rust Best Practices. *(Q2)*
- Formatgleiche Ausgabe zu abaplint. Gleich sein muss nur der Inhalt der Befunde. *(Q2)*
- `abaplint.json` direkt lesen (kein Drop-in). *(Q2)*
- Unterstützung von ABAP-Releases vor S/4HANA (SAP_BASIS < 7.50). *(Q10)*
- Eclipse ADT-Integration ist vorerst nicht geplant, wird später geprüft. *(Q8)*
- **[OFFEN Q4]** weitere Nicht-Ziele

## 4. Erfolgskriterien
Die erste Version ist erfolgreich, wenn:
- abaplint (gepinnte Version) und kirigami auf dem öffentlichen Korpus mit dem Clean-Profil für die MVP-Regeln dieselben Befunde liefern. Abweichungen sind einzeln dokumentiert und begründet.
- die Performance-Ziele aus NFR-01 erreicht sind.
- kirigami auf Korpus und beim Fuzzing nie abstürzt.
- Nils' privater Korpus vollständig durchläuft, ohne Parserfehler auf gültigem Code.
*(Q14)*

## 5. Funktionale Anforderungen
Jede Anforderung hat eine stabile ID (FR-xx), auf die Issues und Tests verweisen.

| ID | Anforderung | Priorität | Quelle |
|---|---|---|---|
| FR-01 | **[OFFEN]** Eingabe: welche Quellen (Dateien im abapGit-Format, Verzeichnis, direkt aus einem SAP-System)? | | Q6 |
| FR-02 | Sprachumfang: ABAP ab S/4HANA (SAP_BASIS 7.50) bis 8.16, Standard ABAP und ABAP Cloud. Ältere Releases werden nicht unterstützt. Ziel ist moderne SAP-Entwicklung. | Muss (MVP) | Q10 |
| FR-02a | Objekttypen: alle, die im abapGit-Format vorkommen, inklusive Nachrichtenklassen, Dynpros, Dictionary-Objekte. | Muss | Q10 |
| FR-02b | CDS-Familie (DDLS, DDLX, DCL, BDEF, SRVD) sowie RAP-Artefakte (Behavior-Definitionen, Events usw.) werden geprüft. | Muss (MVP) | Q10 |
| FR-03 | **[OFFEN]** Regelwerk: welche Regelkategorien zuerst? | | Q8 |
| FR-10 | Unterdrückung im Code: kirigami versteht alle Pragmas (`##…`) und Pseudo-Kommentare (`"#EC …`), die abaplint versteht. Kein eigenes Unterdrückungsformat. | Muss (MVP) | Q12 |
| FR-11 | Ausschluss ganzer Dateien über Muster im gitignore-Stil in `kirigami.toml`, global und je Regel. `.gitignore` wird standardmäßig beachtet. | Muss (MVP) | Q12 |
| FR-12 | Abhängigkeiten auf SAP-Standardobjekte: wie bei abaplint als Git-Repos oder Ordner in der `kirigami.toml` angebbar; der Import übernimmt sie aus der `abaplint.json`. Standardmäßig tolerant: ohne Abhängigkeiten werden unbekannte Objekte nicht als Fehler gemeldet, sodass es ohne Konfiguration keine Fehlalarme gibt. | Muss (MVP) | Q15 |
| FR-08 | Vollständiger, fehlertoleranter Syntaxbaum für jede ABAP-Anweisung als Grundlage aller Regeln. | Muss | Q4 |
| FR-04 | Konfiguration in einer eigenen `kirigami.toml` (analog zu `origami.toml`). | Muss | Q2 |
| FR-04a | Import-Befehl: liest eine `abaplint.json` und erzeugt eine gleichwertige `kirigami.toml`. | Muss | Q2 |
| FR-04b | Eingebaute Profile, wählbar mit `extends` in der `kirigami.toml` und einzeln überschreibbar: `recommended` (wenige, unstrittige Regeln), `clean` (entspricht dem abaplint-clean-code-Profil), `all` (alle Regeln). Ohne `kirigami.toml` gilt `recommended`. | Muss (MVP) | Q17 |
| FR-05 | Ausgabe im Terminal: moderne, farbige Darstellung mit Codeausschnitt und Markierung (Stil rustc/clippy) sowie kompakte Einzeiler-Variante. | Muss (MVP) | Q8 |
| FR-05a | Maschinenlesbare Ausgabe: JSON und SARIF. | Muss (MVP) | Q8 |
| FR-05b | GitHub Action mit Annotationen. Checkstyle/JUnit für GitLab und Azure später. | Muss (MVP) / Später | Q8 |
| FR-09 | MCP-Server (`kirigami --mcp`) und kompakte Agenten-Ausgabe. | Muss (MVP) | Q8 |
| FR-06 | Automatische Korrekturen: `kirigami fix` auf der Kommandozeile und Quickfixes in VS Code. Jede Regel kann einen Fix mitbringen. Eigene Fix-Engine, keine gemeinsame mit origami; Überschneidungen mit `origami fix` werden anfangs in Kauf genommen. Langfristig könnten Fixes von origami nach kirigami wandern, nie umgekehrt. Formatierung bleibt Aufgabe von origami. | Muss | Q9 |
| FR-07 | VS Code Extension auf Basis eines Language Servers (LSP). | Muss (MVP) | Q2, Q8 |

## 6. Nicht-funktionale Anforderungen
| ID | Qualitätsmerkmal | Anforderung | Quelle |
|---|---|---|---|
| NFR-01 | Performance | Gemessen auf aktuellem Mac: ganzer Korpus (50.000 Zeilen, alle MVP-Regeln, Start eingerechnet) unter 1 s und mindestens 10-mal schneller als abaplint mit gleichem Profil; eine Datei im Editor unter 10 ms; nutzt alle Kerne; Speicher wächst linear. Benchmarks laufen in CI, blockieren aber zunächst nicht. Nach der ersten Version wird eine Baseline gezogen und dann entschieden, ob optimiert wird und ab wann Regressionen blockieren. | Q7 |
| NFR-06 | Verlässlichkeit | Professioneller Linter: belastbar, aussagekräftige Befunde, stabil (kein Absturz bei beliebiger Eingabe), deterministisch und idempotent (gleiche Eingabe, gleiche Befunde, in gleicher Reihenfolge). | Q4 |
| NFR-07 | Wartbarkeit der Regeln | Jede Regel ist eine eigene Datei; eine Linter-Engine führt die registrierten Regeln aus. Regeln lassen sich einzeln hinzufügen, austauschen und pflegen, ohne die Engine anzufassen. | Q4 |
| NFR-08 | Testbarkeit | Tests mit Fixtures und einem Korpus echten ABAP-Codes (stellt Nils bereit). Jede Regel hat eigene Fixtures. Öffentlicher Korpus aus Open-Source-Repos (wie origami und abaplints Regressionstest), Kundencode bleibt lokal und wird nie eingecheckt, siehe DESIGN Kap. 11. Privater Korpus: (a) moderne Entwicklung (RAP-Business-Objekte und Umfeld), (b) Legacy-Pakete mit Dynpros; je etwa 20.000 bis 50.000 Zeilen. | Q4, Q6 |
| NFR-02 | Plattformen / Distribution | Wie origami: crates.io, Release-Binaries über GitHub, Versionierung mit release-please, GitHub-Workflows. Homebrew über den Tap `nimble-123/tap`. Repo-Secrets `CARGO_REGISTRY_TOKEN`, `HOMEBREW_TAP_TOKEN` und `RELEASE_PLEASE_TOKEN` sind hinterlegt. | Q2 |
| NFR-05 | Implementierung | Idiomatisches Rust nach gängigen Best Practices; keine Anlehnung an abaplints Code-Struktur. | Q2 |
| NFR-03 | Erweiterbarkeit (eigene Regeln) | MVP: nur über Konfiguration eingebauter Regeln mit reichen Optionen (z. B. Namenskonventionen per Regex, Listen verbotener Anweisungen). Plugins (z. B. WebAssembly) als späteres Ziel offen halten; die Regel-API wird so geschnitten, dass das möglich bleibt. | Q13 |
| NFR-04 | Lizenz / Open Source | MIT. Repo zunächst privat. | Q11 |

## 7. Abgrenzung (Out of Scope)
**[OFFEN]**

## 8. Meilensteine
**[OFFEN Q17]** Fest steht: Die erste lauffähige Version lintet bereits echten ABAP-Code sinnvoll, nicht nur einen Prototyp. *(Q4)*

**Vorgehen (Q5):** Die erste Version enthält aus jedem Bereich mindestens eine Regel, sodass die gesamte Grundfunktionalität (Lexer, Parser, Engine, Konfiguration, Ausgabe, Semantik) einmal durchlaufen wird und sich die Performance messen lässt. Danach ein großer Test gegen den Korpus, dann werden Regeln schrittweise ergänzt. Gruppierung und Einsortierung der Regeln übernehmen wir von abaplint, siehe [Regelkatalog](docs/rules/abaplint-catalog.md).

Referenzprofil für G1: [abaplint-clean-code, Profil „clean“](https://github.com/mbtools/abaplint-clean-code/blob/master/configs/clean/abaplint.json), nah an SAPs Clean-ABAP-Styleguide.

**[OFFEN]** Vorschlag MVP-Regeln, noch zu bestätigen: `parser_error`, `begin_end_names` (Syntax); `line_length`, `sequential_blank` (Stil); `preferred_compare_operator`, `obsolete_statement`, `method_length` (Clean ABAP); `unreachable_code`, `implement_methods` (Semantik, letztere objektübergreifend).

## 9. Risiken und offene Fragen
- Die ABAP-Grammatik ist groß und kontextabhängig (Schlüsselwörter sind keine reservierten Wörter, Makros, Kettensätze). Der Parser ist das größte technische Risiko.
- Siehe [docs/grilling/questions.md](docs/grilling/questions.md).
