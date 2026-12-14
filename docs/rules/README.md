# Regeln

Die Regeln von kirigami, eine Datei je Regel unter [`crates/kirigami_rules/src/rules/`](../../crates/kirigami_rules/src/rules/). `kirigami rules` listet sie mit Gruppe, Schweregrad und Profilen, `kirigami rules <id>` zeigt Beschreibung, Beispiele, Optionen und Standardkonfiguration. Vorlage ist abaplint ([Regelkatalog](abaplint-catalog.md)); IDs, Optionen und Meldungen folgen abaplint, Optionen in `snake_case` (`maxIssuesPerFile` → `max_issues_per_file`).

| Regel | Gruppe | Standard | recommended | clean | Fix |
|---|---|---|---|---|---|
| `bdef_parser_error` | Syntax | error | ✓ | | |
| `begin_end_names` | Syntax | error | ✓ | ✓ | ✓ |
| `cds_parser_error` | Syntax | error | ✓ | | |
| `line_length` | Styleguide | warning | ✓ | ✓ | |
| `method_length` | Styleguide | warning | | ✓ | |
| `obsolete_statement` | Styleguide | warning | ✓ | ✓ | ✓ |
| `parser_error` | Syntax | error | ✓ | ✓ | |
| `preferred_compare_operator` | Sonstige | warning | | ✓ | ✓ |
| `sequential_blank` | Whitespace | warning | ✓ | ✓ | ✓ |

Den Schweregrad setzt abaplint für jede Regel auf `error`; kirigami unterscheidet Syntaxregeln (`error`) von Stilregeln (`warning`). Der Inhalt der Befunde ist davon nicht berührt.

## Abweichungen von abaplint

Bewusste Abweichungen; Funde aus dem Paritätstest kommen als Issues mit Label `parity` dazu.

| Regel | Abweichung | Grund |
|---|---|---|
| `parser_error` | Meldung und Bereich kommen vom kirigami-Parser (`DATA statement: incomplete statement` an der Stelle des Fehlers, `missing ENDIF` am Block) statt `Statement does not exist …` über die ganze Anweisung. Nicht lesbare Dateien (kein UTF-8) sind ein Befund. | Genauere Meldungen; die Datei und Anweisung stimmen überein. |
| `cds_parser_error` | Prüft auch Access Controls (DCL) und Service-Definitionen (SRVD); die Meldung nennt den ersten Fehler mit Zeile und Spalte. | abaplint hat für DCL und SRVD keinen Parser; kirigami schon (FR-04). |
| `begin_end_names` | Dateien mit irgendeinem Syntaxfehler werden übersprungen. | Entspricht abaplint, das bei unbekannten Anweisungen oder fehlender Struktur abbricht. |
| `obsolete_statement` | Keine Fixes in Kettensätzen; `cl_abap_regex` und `cl_abap_matcher` werden ohne Rücksicht auf Groß- und Kleinschreibung erkannt. | Der Fix ersetzt die ganze Anweisung und würde den Kettensatz zerstören; ABAP unterscheidet bei Namen keine Groß- und Kleinschreibung. |
| `sequential_blank` | Der Fix löscht genau die überzähligen Leerzeilen. | Gleiches Ergebnis wie abaplint, auch am Dateiende. |
