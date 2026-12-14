<!--
Der Titel wird beim Squash-Merge zum Commit auf main und muss ein Conventional Commit sein:
typ(scope): was sich ändert, im Imperativ. Siehe CONTRIBUTING.md.
-->

## Zusammenfassung

Was ändert sich und warum. Issue verlinken (`Closes #123`), PRD-IDs nennen (z. B. FR-11).

## Nachweis

Woran man sieht, dass es funktioniert: Tests, Fixtures, Korpus- oder Paritätslauf, vorher und nachher.

## Dokumente

- [ ] PRD, ARCHITECTURE und DESIGN beschreiben den neuen Stand (oder sind nicht betroffen)
- [ ] Keine Historie und kein Backlog in den Dokumenten

## Risiko

**Umkehrbar:** ja oder nein. Lässt sich die Änderung nach einem Release zurücknehmen?

**Reichweite:** was sich sonst ändert und für wen (Befunde, Konfiguration, CLI-Vertrag, Ausgabeformate, nur Doku …).
