# ADR-0003: ABAP-Anweisungen werden über eine Grammatiktabelle geparst

- Status: akzeptiert

## Kontext
ABAP hat mehrere hundert Anweisungen mit je eigenen Zusätzen, keine reservierten Wörter und Kettensätze, in denen derselbe Kopf mit mehreren Teilen kombiniert wird. Der Parser muss jede Anweisung in ihre Teile zerlegen, nie abbrechen und mit dem Korpus wachsen (FR-05, NFR-02, Risiko „ABAP-Grammatik“ in ARCHITECTURE Kap. 11).

## Entscheidung
- Die Struktur jeder Anweisung steht als Zeile in einer Tabelle (`crates/kirigami_parser/src/abap/grammar/rules.rs`): Knotenart und Grammatik in einer kleinen PEG-Notation (Schlüsselwörter, Satzzeichen, benannte Regeln, Folge, Alternative, Option, Wiederholung, Vorausschau).
- Die Tabelle wird beim ersten Parsen einmal übersetzt und dann interpretiert. Eine Anweisung wird nur gegen die Grammatiken geprüft, die mit ihrem ersten Wort beginnen können, danach gegen die allgemeinen (Zuweisung, Methodenaufruf).
- Ausdrücke, Bedingungen und Open SQL sind handgeschriebene Parser, die die Grammatik als eingebaute Regeln aufruft.

## Alternativen
- Handgeschriebener rekursiver Abstieg für jede Anweisung: viel gleichförmiger Code, Zusätze schwer zu überblicken.
- Parser-Generator (z. B. LALR, tree-sitter): ABAP-Schlüsselwörter hängen vom Kontext ab, Kettensätze und Fehlertoleranz passen schlecht zu generierten Tabellen; zusätzliche Build-Abhängigkeit.
- Grammatik in einer externen Datei: kein Gewinn gegenüber einer Rust-Tabelle, die der Compiler mit ausliefert.

## Konsequenzen
- Eine neue Anweisung oder ein neuer Zusatz ist meist eine Zeile; Tests prüfen, dass die Tabelle übersetzbar ist und jede Anweisungsart eine Grammatik hat.
- PEG wählt die erste passende Alternative: Reihenfolge und Vorausschau in der Tabelle sind Teil der Grammatik.
- Das Interpretieren kostet etwas Zeit gegenüber festem Code; der Korpus-Lauf in CI misst sie (NFR-01).
