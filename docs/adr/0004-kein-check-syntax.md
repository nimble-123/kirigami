# ADR-0004: Keine Regel `check_syntax`

- Status: akzeptiert

## Kontext
abaplints `check_syntax` ist die volle Syntax- und Typprüfung: unbekannte Variablen, Typen und Methoden, falsche Typen in Anweisungen (`LOOP AT` über etwas, das keine Tabelle ist) und mehr. Sie braucht die Typen aller verwendeten Objekte, auch der SAP-Standardobjekte, die abaplint über Abhängigkeiten wie `abaplint/deps` bekommt; ohne sie meldet sie Fehlalarme. Projekte, die nach kirigami wechseln, verlieren diese Befunde (Issue 132). kirigami hat seit Issue 79 eine Typanalyse für einzelne Regeln, die bei unbekannten Objekten tolerant bleibt (PRD: SAP-Standardobjekte tolerant per Default).

## Entscheidung
- kirigami hat vorerst keine Regel `check_syntax`. Ein kleinerer Ausschnitt (unbekannte lokale Variablen, Methoden eigener Klassen) wäre machbar, hieße aber nicht mehr dasselbe wie abaplints Regel und würde unter ihrem Namen andere Befunde liefern.
- `kirigami import` sagt es ausdrücklich: Eine `abaplint.json` mit `check_syntax` gibt eine eigene Warnung (`kirigami has no full syntax and type check; unknown variables, types and methods are not reported`), nicht nur den Eintrag in der Liste fehlender Regeln. Die Regelübersicht (`docs/rules/README.md`) nennt die Lücke.
- Wer die Typprüfung braucht, lässt abaplint mit `check_syntax` zusätzlich laufen; die übrigen Regeln deckt kirigami ab.

## Alternativen
- Eigene Regel `check_syntax` mit kleinerem, dokumentiertem Umfang: schließt einen Teil der Lücke, aber Parität mit abaplint (PRD G1) wäre für diese Regel nicht erreichbar, und gleiche Regel-IDs mit anderen Ergebnissen verwirren beim Umstieg.
- Volle Typprüfung wie abaplint: braucht die Typen der SAP-Standardobjekte und ist ein eigenes Vorhaben; offen für später.

## Konsequenzen
- Der Umstieg verliert die Befunde von `check_syntax` sichtbar statt still.
- Eine spätere Regel mit eigenem Namen (etwa `unknown_identifiers`) bleibt möglich, ohne diese Entscheidung zu brechen.
