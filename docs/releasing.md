# Releases

Ein Release entsteht aus den Conventional Commits auf `main` (siehe [CONTRIBUTING.md](../CONTRIBUTING.md)).

1. **release-please** (`.github/workflows/release-please.yml`) hält einen Release-PR offen. Er hebt die Version in `Cargo.toml` (alle Stellen mit `x-release-please-version`), in `Cargo.lock` und in `.release-please-manifest.json` und schreibt `CHANGELOG.md`. Hat sich `crates/abap_syntax` geändert, hebt derselbe PR auch die eigene Version von `abap-syntax` (siehe unten).
2. Der Merge dieses PRs setzt den Tag `vX.Y.Z` und legt das GitHub-Release an. Er ist die Freigabe: danach wird veröffentlicht, und eine Version auf crates.io lässt sich nicht zurücknehmen.
3. Der Tag startet `.github/workflows/release.yml`:

| Job | Ergebnis |
|---|---|
| `version` | Der Tag stimmt mit `Cargo.toml` und `editors/vscode/package.json` überein (release-please hebt beide) |
| `build` | Binary `kirigami-<version>-<ziel>` mit `.sha256` für macOS (x86_64, arm64), Windows (x86_64, arm64), Linux (x86_64, arm64 mit glibc 2.17; x86_64 musl); reproduzierbare Build-Einstellungen, ohne Build-Cache |
| `smoke` | Jedes Binary startet auf seiner Plattform und meldet die Version des Tags; Linux-Binaries brauchen höchstens glibc 2.17 |
| `vsix` | VS Code Extension (`editors/vscode`) je Plattform mit eingebautem Binary; die Veröffentlichungswerkzeuge stehen gesperrt in `tools/publish` |
| `sbom` | CycloneDX-SBOM des Binarys |
| `release` | Provenance-Attestierung (`gh attestation verify DATEI --repo nimble-123/kirigami`) und Upload aller Assets |
| `homebrew` | `Formula/kirigami.rb` im Tap `nimble-123/homebrew-tap` (`brew install nimble-123/tap/kirigami`), erzeugt von `scripts/homebrew-formula.sh` |
| `crates` | Alle veröffentlichbaren Crates in Abhängigkeitsreihenfolge auf crates.io; bereits veröffentlichte werden übersprungen, sodass ein erneuter Lauf nach einem Teilerfolg funktioniert |
| `vscode-publish` | VS Code Marketplace und Open VSX per Trusted Publishing (OIDC, Umgebung `vscode-marketplace`) |

## Secrets

| Secret | Wofür | Fehlt es |
|---|---|---|
| `RELEASE_PLEASE_TOKEN` | release-please; mit dem Standard-Token würde der Tag den Release-Workflow nicht starten | Release-PR entsteht, der Tag startet aber keinen Workflow |
| `CARGO_REGISTRY_TOKEN` | Veröffentlichung auf crates.io | Nur Probelauf (`cargo publish --dry-run`) |
| `HOMEBREW_TAP_TOKEN` | Schreibzugriff auf `nimble-123/homebrew-tap` | Formel wird nicht aktualisiert |
| `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD`, `APPLE_API_KEY`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER` | Signieren und Notarisieren der macOS-Binaries | Binaries bleiben unsigniert |
| `WINDOWS_CERT_PFX`, `WINDOWS_CERT_PASSWORD` | Signieren der Windows-Binaries | Binaries bleiben unsigniert |

## abap-syntax

`abap-syntax` hat eine eigene Versionslinie, weil origami es von crates.io einbindet ([ADR-0001](adr/0001-gemeinsame-syntax-basis-mit-origami.md), [DESIGN.md Kap. 2.2](../DESIGN.md#22-version-und-stabilität)). release-please führt es als zweite Komponente:

- Die eigene Versionslinie beginnt bei 0.7.0, das mit kirigami 0.7.0 veröffentlicht wurde: `last-release-sha` in `release-please-config.json` zeigt auf diesen Release-Commit, weil es für `abap-syntax` noch keinen eigenen Tag gibt. release-please sammelt Commits nur bis zu diesem Commit.
- Commits, die `crates/abap_syntax` ändern, heben seine Version in `crates/abap_syntax/Cargo.toml` und in der Workspace-Abhängigkeit in `Cargo.toml`; das Changelog steht in `crates/abap_syntax/CHANGELOG.md`.
- Ändert ein Release beide Komponenten, enthält ein gemeinsamer Release-PR beide; sonst trägt der PR nur die eine.
- Der Merge setzt den Tag `abap-syntax-vX.Y.Z` und legt ein GitHub-Release an, das nicht als neuestes Release gilt (`releases/latest` bleibt bei kirigami).
- Der Tag startet `.github/workflows/release-abap-syntax.yml`: Tag gegen Version prüfen, Probelauf, Veröffentlichung nur dieses Crates. Der Job `crates` in `release.yml` veröffentlicht `abap-syntax` mit, falls die Version noch fehlt; beide Jobs laufen nie gleichzeitig (Concurrency-Gruppe `crates-io`), und der zweite überspringt eine schon veröffentlichte Version.

Veröffentlichte Pakete: `abap-kirigami` (Binary `kirigami`) und `abap-syntax`. Der Name `kirigami` ist auf crates.io vergeben.
