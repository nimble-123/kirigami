# JSON-Schemas der Ausgaben

| Schema | Ausgabe |
|---|---|
| [check.schema.json](check.schema.json) | `kirigami check --format json` (und `kirigami fix --format json`, MCP-Werkzeug `check` mit `format: json`) |
| [model.schema.json](model.schema.json) | `kirigami model`, MCP-Werkzeug `model` |

Beide folgen JSON Schema 2020-12. Für SARIF gilt das Schema SARIF 2.1.0; die Regeln tragen dort `properties.group`, `properties.tags` und bei Sicherheitsregeln `properties.security-severity` (DESIGN Kap. 9).

## Kompatibilität

Jede Ausgabe trägt ihre Schemaversion im Feld `version`.

- **Innerhalb einer Version** kommen nur Dinge hinzu: neue Felder, neue Werte bei Feldern mit festen Werten (etwa neue Kantenarten in `edge` oder neue Anweisungsarten), neue optionale Teile. Die Schemas erlauben deshalb unbekannte Felder.
- **Eine neue Version** gibt es, wenn ein Feld umbenannt, entfernt oder in seiner Bedeutung oder seinem Typ geändert wird. Das Schema der alten Version bleibt dann unter einem eigenen Namen erhalten.
- **Verbraucher** prüfen `version`, übergehen unbekannte Felder und behandeln unbekannte Werte wie „sonstige“.

Die CI prüft die JSON-Ausgabe über alle Fixtures und das Modell des Demo-Projekts `tests/model` gegen die Schemas; ein Test in `kirigami_engine` stellt sicher, dass `model.schema.json` jedes Feld des Modells beschreibt.
