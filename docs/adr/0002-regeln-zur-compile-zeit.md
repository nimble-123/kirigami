# ADR-0002: Regeln werden zur Compile-Zeit eingebunden

- Status: akzeptiert

## Kontext
Jede Regel soll eine eigene Datei sein, die eine Engine ausführt, sodass Regeln leicht hinzugefügt, ausgetauscht und gepflegt werden können (PRD NFR-03). Gleichzeitig soll kirigami deutlich schneller sein als abaplint (NFR-01).

## Entscheidung
- Jede Regel ist ein Modul `crates/kirigami_rules/src/rules/<regel_id>.rs` und wird beim Kompilieren automatisch registriert: Ein Build-Script liest das Verzeichnis und erzeugt Moduldeklarationen und die Liste der Einträge. Link-Sections (`linkme`, `inventory`) scheiden aus, weil sie `unsafe`-Attribute brauchen (der Workspace verbietet `unsafe_code`) und vom Linker der Plattform abhängen.
- Regeln melden sich für Knotentypen an; die Engine läuft je Datei einmal über den Baum und ruft nur die angemeldeten Regeln auf.
- Eigene Anforderungen von Teams werden über Optionen eingebauter Regeln abgedeckt. Die Regel-Schnittstelle bleibt so geschnitten, dass später Plugins (z. B. WebAssembly) möglich sind.

## Alternativen
- Regeln zur Laufzeit als dynamische Bibliotheken laden: Rust hat keine stabile ABI, das Laden ist plattformabhängig und fehleranfällig.
- Registrierung über Link-Sections (`linkme`): ohne Build-Script, aber mit `unsafe`-Attributen und plattformabhängig.
- Regeln als WebAssembly-Plugins: flexibel, aber langsamer und aufwendiger; als späteres Ziel offen.
- Deklarative Regeln in der Konfiguration: deckt nur einfache Muster ab.

## Konsequenzen
- Eine neue Regel braucht nur ihre Datei und ihre Fixtures, aber ein neues Release.
- Keine Laufzeitkosten für das Laden von Regeln; der Compiler prüft jede Regel gegen die Schnittstelle.
