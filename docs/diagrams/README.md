# Diagramme

Quellen der Diagramme in `docs/assets/`, erstellt mit dem [diagram-design Skill](https://github.com/cathrynlavery/diagram-design) und dem Profil [`kirigami`](style-kirigami.md): Tokyo-Night-Basis wie origami, Orange als Akzent. Die Datei `.diagram-design` im Repo-Wurzelverzeichnis wählt dieses Profil; um es zu nutzen, `style-kirigami.md` nach `~/.diagram-design/profiles/kirigami.md` kopieren.

```sh
python3 docs/diagrams/build.py   # schreibt kontext, bausteine, ablauf (hell und dunkel) als HTML
# danach je Seite das <svg> exportieren, aus dem Skill-Verzeichnis:
python3 scripts/export_svg.py <repo>/docs/diagrams/kontext.html <repo>/docs/assets/kontext.svg
```

Prüfen mit `scripts/self_check.py` und `scripts/verify_geometry.py` aus dem Skill. Icons: Tabler Icons (MIT), übernommen aus dem Skill.
