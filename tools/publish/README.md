# tools/publish

Gesperrte Versionen von `vsce` und `ovsx` für den Job `vscode-publish` in [release.yml](../../.github/workflows/release.yml). Der Job installiert sie mit `npm ci --ignore-scripts` aus der `package-lock.json`, damit beim Veröffentlichen keine Abhängigkeit unkontrolliert nachrückt. Updates kommen über Dependabot.
