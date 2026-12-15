# Regeln

Die Regeln von kirigami, eine Datei je Regel unter [`crates/kirigami_rules/src/rules/`](../../crates/kirigami_rules/src/rules/). `kirigami rules` listet sie mit Gruppe, Schweregrad und Profilen, `kirigami rules <id>` zeigt Beschreibung, Beispiele, Optionen und Standardkonfiguration. Vorlage ist abaplint ([Regelkatalog](abaplint-catalog.md)); IDs, Optionen und Meldungen folgen abaplint, Optionen in `snake_case` (`maxIssuesPerFile` → `max_issues_per_file`).

| Regel | Gruppe | Standard | recommended | clean | Fix |
|---|---|---|---|---|---|
| `bdef_parser_error` | Syntax | error | ✓ | | |
| `begin_end_names` | Syntax | error | ✓ | ✓ | ✓ |
| `cds_parser_error` | Syntax | error | ✓ | | |
| `implement_methods` | Syntax | error | ✓ | ✓ | ✓ |
| `line_length` | Styleguide | warning | ✓ | ✓ | |
| `method_length` | Styleguide | warning | | ✓ | |
| `obsolete_statement` | Styleguide | warning | ✓ | ✓ | ✓ |
| `parser_error` | Syntax | error | ✓ | ✓ | |
| `preferred_compare_operator` | Sonstige | warning | | ✓ | ✓ |
| `sequential_blank` | Whitespace | warning | ✓ | ✓ | ✓ |
| `unreachable_code` | Sonstige | error | ✓ | ✓ | |

Den Schweregrad setzt abaplint für jede Regel auf `error`; kirigami unterscheidet Syntaxregeln (`error`) von Stilregeln (`warning`). Der Inhalt der Befunde ist davon nicht berührt.

## Abweichungen von abaplint

Der Paritätstest (`cargo xtask parity`, DESIGN Kap. 11) vergleicht kirigami mit der gepinnten abaplint-Version über den öffentlichen Korpus; jede Abweichung dort steht mit Begründung in [`corpus/parity-exceptions.toml`](../../corpus/parity-exceptions.toml), offene Funde kommen als Issues mit Label `parity` dazu. Die bewussten Abweichungen je Regel:

| Regel | Abweichung | Grund |
|---|---|---|
| `parser_error` | Meldung und Bereich kommen vom kirigami-Parser (`DATA statement: incomplete statement` an der Stelle des Fehlers, `missing ENDIF` am Block) statt `Statement does not exist …` über die ganze Anweisung. Nicht lesbare Dateien (kein UTF-8) sind ein Befund. | Genauere Meldungen; die Datei und Anweisung stimmen überein. |
| `cds_parser_error` | Prüft auch Access Controls (DCL) und Service-Definitionen (SRVD); die Meldung nennt den ersten Fehler mit Zeile und Spalte. | abaplint hat für DCL und SRVD keinen Parser; kirigami schon (FR-04). |
| `begin_end_names` | Dateien mit irgendeinem Syntaxfehler werden übersprungen. | Entspricht abaplint, das bei unbekannten Anweisungen oder fehlender Struktur abbricht. |
| `obsolete_statement` | Keine Fixes in Kettensätzen; `cl_abap_regex` und `cl_abap_matcher` werden ohne Rücksicht auf Groß- und Kleinschreibung erkannt. | Der Fix ersetzt die ganze Anweisung und würde den Kettensatz zerstören; ABAP unterscheidet bei Namen keine Groß- und Kleinschreibung. |
| `sequential_blank` | Der Fix löscht genau die überzähligen Leerzeilen. | Gleiches Ergebnis wie abaplint, auch am Dateiende. |
| `implement_methods` | Eine Oberklasse, die weder im Projekt noch in den Abhängigkeiten liegt, gilt als vollständig; Interfaces ohne Quelle werden übersprungen. Fehlende Methoden lokaler Klassen werden in der Datei der Implementierung gemeldet (bei globalen Klassen also in `locals_imp`). Der Fix fügt einen Methoden-Rumpf mit `RETURN.` ein. | Ohne SAP-Standardobjekte (tolerant per Default) wären Treffer gegen `cl_*`/`if_*` Fehlalarme; abaplint meldet ohne Abhängigkeit einen Syntaxfehler. |
| `method_length` | Ein Makroaufruf zählt als eine Anweisung, der SQLScript-Rumpf einer AMDP-Methode zählt nicht als ABAP-Anweisungen. | abaplint expandiert Makros und zerlegt SQLScript wie ABAP; kirigami expandiert keine Makros (Issue #63). |
| alle Regeln | Keine Befunde aus Makro-Rümpfen; abaplint meldet sie an der Aufrufstelle. Generierte Objekte (`[skip_generated]`) werden standardmäßig übersprungen, bei abaplint nur, wenn `global.skipGenerated…` gesetzt ist. | Makros: Issue #63. Befunde in generiertem Code lassen sich nicht beheben. |
| `unreachable_code` | `RAISE RESUMABLE EXCEPTION` beendet den Block nicht. | Nach der Behandlung kann die Ausführung hinter der Anweisung weitergehen; abaplint hat das als offenen Punkt. |
