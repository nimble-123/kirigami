# Architekturdokumentation: kirigami

Gliederung nach [arc42](https://arc42.org/overview) (Version 8/9). Alle Diagramme werden mit dem diagram-design Skill erstellt und unter `docs/diagrams/` abgelegt.

> Status: Gerüst. Inhalte folgen aus dem [PRD](PRD.md) und der Grilling-Session.

## 1. Einführung und Ziele
### 1.1 Aufgabenstellung
Kurzfassung der wesentlichen funktionalen Anforderungen, siehe [PRD.md](PRD.md) Kap. 5.
### 1.2 Qualitätsziele
Die drei bis fünf wichtigsten Qualitätsziele (Details in Kap. 10). **[OFFEN]**
### 1.3 Stakeholder
| Rolle | Erwartungshaltung |
|---|---|
| **[OFFEN]** | |

## 2. Randbedingungen
### 2.1 Technische Randbedingungen
- Implementierungssprache: Rust.
- **[OFFEN]** Minimale Rust-Version (MSRV), Zielplattformen.
### 2.2 Organisatorische Randbedingungen
- Spezifikationsgetriebene Arbeitsweise: PRD, ARCHITECTURE und DESIGN als gepflegte Quelle der Wahrheit, Arbeit über GitHub Issues und Meilensteine.
- Lizenz: MIT.
### 2.3 Konventionen
- Architekturentscheidungen als ADR in `docs/adr/`.
- Diagramme ausschließlich mit dem diagram-design Skill.

## 3. Kontextabgrenzung
### 3.1 Fachlicher Kontext
*Diagramm: Systemkontext (folgt).* Nachbarsysteme: Entwickler:in, CI-System, Editor, Quellcode-Repository, ggf. SAP-System. **[OFFEN]**
### 3.2 Technischer Kontext
*Diagramm: technischer Kontext (folgt).* Kanäle: CLI, Dateisystem, ggf. LSP über stdio, ggf. RFC/ADT. **[OFFEN]**

## 4. Lösungsstrategie
**[OFFEN]** Zentrale Entscheidungen, z. B. Parser-Ansatz (handgeschrieben vs. Generator), Syntaxbaum-Modell (lossless CST), Parallelisierung, Regel-API.

## 5. Bausteinsicht
### 5.1 Ebene 1: Whitebox Gesamtsystem
*Diagramm: Bausteine Ebene 1 (folgt).* Vorläufige Kandidaten (Cargo-Workspace):
| Baustein | Verantwortung |
|---|---|
| `lexer` | Zerlegt ABAP-Quelltext in Tokens |
| `parser` | Baut einen Syntaxbaum aus Tokens |
| `semantic` | Symbole, Typen, Objektbezüge (falls benötigt) |
| `rules` | Regeln und Regel-Engine |
| `config` | Lädt und validiert Konfiguration |
| `reporter` | Ausgabeformate |
| `cli` | Kommandozeile |
| `lsp` | Editor-Integration (optional) |
### 5.2 Ebene 2
**[OFFEN]**

## 6. Laufzeitsicht
*Diagramm: Ablauf eines Lint-Laufs (folgt).* Szenarien: Lint-Lauf über ein Repository, Lint einer einzelnen Datei im Editor, Autofix. **[OFFEN]**

## 7. Verteilungssicht
**[OFFEN]** Einzelnes Binary, Distribution (cargo, Homebrew, GitHub Releases, npm-Wrapper, Container-Image).

## 8. Querschnittliche Konzepte
- Fehlerbehandlung und Fehlertoleranz des Parsers
- Diagnosemodell (Position, Schweregrad, Regel-ID, Fix-Vorschlag)
- Konfigurationskonzept
- Unterdrückung von Befunden im Code (Pseudo-Kommentare)
- Logging und Telemetrie
- Teststrategie (Snapshot-Tests, Korpus realer ABAP-Quellen)
**[OFFEN]**

## 9. Architekturentscheidungen
| ADR | Titel | Status |
|---|---|---|
| [ADR-0001](docs/adr/0001-gemeinsame-syntax-basis-mit-origami.md) | Gemeinsame Syntax-Basis mit origami | vorgeschlagen |

## 10. Qualitätsanforderungen
### 10.1 Qualitätsbaum
**[OFFEN]**
### 10.2 Qualitätsszenarien
| ID | Szenario | Messgröße |
|---|---|---|
| **[OFFEN]** | | |

## 11. Risiken und technische Schulden
| Risiko | Beschreibung | Maßnahme |
|---|---|---|
| Parser-Komplexität | ABAP hat keine reservierten Wörter, viele Sprachversionen und Sonderfälle | **[OFFEN]** |

## 12. Glossar
| Begriff | Bedeutung |
|---|---|
| ABAP | Advanced Business Application Programming, Programmiersprache von SAP |
| abapGit | Werkzeug und Dateiformat, um ABAP-Objekte in Git abzulegen |
| ATC | ABAP Test Cockpit, SAPs eingebautes Prüfwerkzeug |
| CST | Concrete Syntax Tree, verlustfreier Syntaxbaum inklusive Whitespace und Kommentaren |
| LSP | Language Server Protocol |
| SARIF | Static Analysis Results Interchange Format |
