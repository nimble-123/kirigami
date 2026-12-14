# kirigami: Logo

kirigami ist das Geschwister von [origami](https://github.com/nimble-123/origami). origami faltet den Code in Form und hat einen Kranich als Logo; kirigami schneidet die Problemstellen heraus und hat eine Schwalbe. Beide Vögel kommen aus derselben Werkstatt: dieselben flachen Facetten, dieselben Fugen, dieselben Tokyo-Night-Farben. Wo origami Blau trägt, trägt kirigami Orange, wie in den Diagrammen ([style-kirigami.md](diagrams/style-kirigami.md)).

## Bildidee

Eine Schwalbe im Flug als Low-Poly-Modell aus sechs flachen Facetten: zwei Rumpfhälften, zwei Flügel, zwei Schwanzfedern. Der tief gegabelte Schwanz ist der Scherenschnitt, das „kiri“ in kirigami. Die Schwalbe fliegt nach rechts oben.

Geometrie, wie beim Kranich:

* Jede Kante läuft in einem Vielfachen von 15°, damit die Schwalbe konstruiert wirkt und nicht gezeichnet. Der Rumpf liegt auf der 45°-Achse; rechter Flügel und rechte Schwanzfeder sind die gespiegelten linken.
* Die Facetten tragen drei Rollen: `ink`, `accent` und `crease`, jede im Wert ihres Themes.
* Zwischen den Facetten läuft eine Fuge: 5 Einheiten auf der 256er-Fläche in den hellen Dateien, 6 in den dunklen und weißen, weil helle Formen auf dunklem Grund größer wirken und die Fugen sonst zulaufen.
* Keine Kontur. Die kleinen Dateien kommen ohne Fugen aus.
* Wortmarke: „kirigami“ in Schibsted Grotesk 800, klein geschrieben, Laufweite −0,02 em, als Pfade gesetzt (SIL Open Font License, erlaubt die Verwendung im Logo). Größe und Grundlinie wie bei origami.

## Dateien

Alle in `docs/assets/`. Helle Dateien gehören auf hellen Grund, `-dark`-Dateien auf dunklen.

| Datei | Verwendung |
| --- | --- |
| `logo.svg`, `logo-dark.svg` | die Marke, ab 48 px |
| `logo-small.svg`, `logo-small-dark.svg` | 32 px und kleiner: ohne Fugen, größer in der Fläche |
| `logo-lockup.svg`, `logo-lockup-dark.svg` | Marke und Wortmarke nebeneinander (README-Kopf) |
| `logo-lockup-stacked.svg`, `logo-lockup-stacked-dark.svg` | Marke über der Wortmarke, für quadratische Flächen |
| `logo-wordmark.svg`, `logo-wordmark-dark.svg` | nur die Wortmarke, wo die Marke schon zu sehen ist |
| `logo-mono.svg`, `logo-white.svg` | einfarbig: `ink` (hell) und Weiß |
| `logo-tile.svg` | die dunkle Marke auf einer dunklen Kachel: VS-Code-Marketplace-Icon, App-Icon |
| `favicon.svg` | die kleine Schwalbe; wechselt mit dem Browser in die dunklen Töne |
| `apple-touch-icon.png` | 180 px, aus der Kachel ohne runde Ecken (iOS rundet selbst) |

Alle Dateien erzeugt [`docs/brand/logo.py`](brand/logo.py); die Geometrie steht nur dort. Das Skript prüft das 15°-Raster. PNG-Icons (VS Code 256 px, Apple Touch 180 px) werden aus `logo-tile.svg` gerendert.

## Farben

| Rolle | Facetten | Hell (Tokyo Night Day) | Dunkel (Tokyo Night) |
| --- | --- | --- | --- |
| `ink` | Rumpf links, Flügel vorn, Schwanzfeder links | `#343B58` | `#C0CAF5` |
| `accent` | Rumpf rechts | `#9A4F00` | `#FF9E64` |
| `crease` | Flügel hinten, Schwanzfeder rechts | `#A8AAB6` | `#3B4261` |
| Kachel | | | `#1A1B26` |

`ink` und `crease` sind dieselben Werte wie beim Kranich; nur der Akzent wechselt von Blau zu Orange. So bleiben beide Logos als Familie erkennbar.

## Regeln

* **Schutzraum:** ein Viertel der Markenhöhe auf jeder Seite frei lassen (bei Lockups ein Viertel der Lockup-Höhe).
* **Mindestgröße:** `logo.svg` 48 px breit, `logo-small.svg` 16 px, Lockup 24 px hoch.
* **Lockup-Abstand:** zwischen Marke und Wortmarke ein Drittel der Lockup-Höhe; die Wortmarke nie als Live-Text neben die Marke setzen.
* **Hintergründe:** helle Dateien auf Weiß oder `#E1E2E7`, dunkle auf `#1A1B26` oder dem dunklen Grund von GitHub; `logo-white.svg` auf farbigem Grund oder Fotos.
* **Nicht:** einzelne Facetten umfärben, Konturen, Schatten oder Verläufe ergänzen, die Schwalbe drehen oder spiegeln, die Fugen in den großen Dateien schließen, dunkle Dateien auf hellen Grund setzen (die `crease`-Facetten verschwinden).
