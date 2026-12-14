# Grilling-Session: Fragenkatalog

Eine Frage nach der anderen. Jede Antwort wird hier protokolliert und dann in PRD, ARCHITECTURE oder DESIGN übertragen.

| Nr | Frage | Antwort | Fließt in |
|---|---|---|---|
| Q1 | Welches Problem soll der Linter lösen, das ATC/Code Inspector und abaplint nicht gut genug lösen? | Dasselbe wie abaplint, aber in Rust und damit schneller. Alternative, kein Ersatz. Vorbild: origami als Alternative zu ABAP Cleaner. | PRD 1 |
| Q2a | Wie kompatibel zu abaplint? | Eigene `kirigami.toml`, Import-Befehl für `abaplint.json`. abaplint nur Ideengeber für Regeln. Befunde inhaltlich gleich bei äquivalentem Profil, Ausgabe neu und modern. Agentic Development, VS Code Extension, release-please, GitHub-Workflows, crates.io wie bei origami. | PRD 3, FR-04, FR-07, NFR-02, NFR-05 |
| Q3a | Lexer/Parser mit origami teilen? | Perspektivisch gemeinsames Crate. Befund origami: kein voller Syntaxbaum, Parser an Layout gekoppelt. Vorschlag siehe ADR-0001. | ARCH 4, 9; ADR-0001 |
| Q4a | Analysetiefe? | Vollständiger Syntaxbaum, professioneller Linter (belastbar, stabil, idempotent). Eine Datei pro Regel, Engine führt Regeln aus. Erste Version lintet echten Code. Tests mit Fixtures und echtem ABAP-Korpus von Nils. | FR-08, NFR-06..08, DESIGN 6 |
| Q5a | Was prüft die erste Version? | Aus jedem Bereich (Syntax, Stil, Clean ABAP, Semantik) etwas, um Grundfunktion und Performance zu bestätigen, dann großer Test, dann schrittweise mehr Regeln. Gruppierung von abaplint übernehmen. Referenzprofil: abaplint-clean-code „clean“. | PRD 8, docs/rules |
| Q6a | Test-Korpus? | Zwei Arten: moderne Business-Objekte (RAP) und Legacy mit Dynpros, je 20.000 bis 50.000 Zeilen. MVP-Auswahl ohne Widerspruch übernommen. | NFR-08 |
| Q12a | Unterdrückung? | Pragmas und Pseudo-Kommentare wie abaplint, kein eigenes Format. Zusätzlich Dateiausschluss mit gitignore-Mustern. | FR-10, FR-11 |
| Q15a | SAP-Standardobjekte? | Abhängigkeiten wie abaplint (Git-Repos/Ordner), Import aus abaplint.json, standardmäßig tolerant. | FR-12 |
| Q16a | Wo lebt das gemeinsame Crate? | Im kirigami-Workspace, veröffentlicht auf crates.io; origami bindet es ein. | ADR-0001 |
| Q2 | Wer nutzt ihn, und in welcher Situation (lokal, CI, Review, Editor)? | Entwickler:innen (VS Code), CI, KI-Agenten (MCP), Umsteiger von abaplint. | PRD 2 |
| Q3 | Was sind die drei wichtigsten Ziele? | | PRD 3 |
| Q4 | Was soll er ausdrücklich nicht können? | | PRD 3 |
| Q5 | Woran messen wir Erfolg? | Parität auf öffentlichem Korpus, NFR-01, kein Absturz, privater Korpus ohne Parserfehler. | PRD 4 |
| Q6 | Woher kommt der Quellcode (abapGit-Dateien, Verzeichnis, SAP-System)? | | FR-01 |
| Q7 | Welche ABAP-Versionen und Sprachvarianten (Standard, ABAP Cloud, CDS, Dynpro, ...)? | Nur S/4HANA (ab 7.50) bis 8.16. Alle Objekttypen inkl. Nachrichtenklassen. CDS-Familie und RAP (Behavior, Events) im MVP. | FR-02 |
| Q8 | Welche Regelkategorien zuerst (Syntaxfehler, Stil, Clean ABAP, Sicherheit, Performance, Namenskonventionen)? | | FR-03 |
| Q9 | Konfigurationsformat, und soll es zu abaplint.json kompatibel sein? | | FR-04 |
| Q10 | Welche Ausgabeformate werden gebraucht? | MVP: Terminal (modern + kompakt), JSON, SARIF, GitHub Action, MCP-Server, VS Code mit LSP. Eclipse ADT später prüfen. | FR-05 |
| Q11 | Automatische Korrekturen und/oder Formatierung (Pretty Printer)? | `kirigami fix` + VS Code Quickfixes, eigene Engine. Überschneidung mit origami ok; später evtl. Fixes von origami nach kirigami, nie umgekehrt. | FR-06 |
| Q12 | Language Server für Editoren (VS Code, Eclipse ADT)? | VS Code über LSP im MVP, ADT nicht geplant. | FR-07 |
| Q13 | Performance-Ziele (Größe typischer Codebasen, Laufzeit)? | Bestätigt: Korpus < 1 s, ≥ 10x abaplint, Datei < 10 ms. CI misst, blockiert anfangs nicht; Baseline nach erster Version. | NFR-01 |
| Q14 | Zielplattformen und Distribution? | | NFR-02 |
| Q15 | Sollen Nutzer eigene Regeln schreiben können, und wenn ja wie (Rust-Plugin, WASM, Skript, deklarativ)? | MVP nur Konfiguration, Plugins später offen. | NFR-03 |
| Q16 | Open Source? Welche Lizenz? | MIT. Kundencode bleibt lokal; öffentlicher Korpus aus SAP-samples, origami-Korpus und abaplint-Regressionsrepos. | NFR-04 |
| Q17 | Was ist das MVP? | | PRD 8 |
