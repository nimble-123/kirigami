// Which kirigami binary the extension starts. No `vscode` import, so the
// unit tests run under plain Node.

import * as path from "node:path";

/** Where the binary comes from: shown in the status bar tooltip. */
export type BinarySource = "setting" | "bundled" | "path";

export interface ServerBinary {
  command: string;
  source: BinarySource;
}

/**
 * The binary: the `kirigami.path` setting, else the one shipped in the VSIX
 * (`bin/` next to the extension), else `kirigami` from PATH.
 */
export function resolveBinary(
  configured: string,
  extensionPath: string,
  platform: NodeJS.Platform,
  exists: (file: string) => boolean,
): ServerBinary {
  const setting = configured.trim();
  if (setting) {
    return { command: setting, source: "setting" };
  }
  const exe = platform === "win32" ? "kirigami.exe" : "kirigami";
  const bundled = path.join(extensionPath, "bin", exe);
  return exists(bundled) ? { command: bundled, source: "bundled" } : { command: "kirigami", source: "path" };
}
