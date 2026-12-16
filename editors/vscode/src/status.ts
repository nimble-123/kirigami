// The status bar item: its text and its hover. Pure functions without a
// `vscode` import, so the unit tests run under plain Node.

import type { BinarySource } from "./binary";

export type ServerState = "starting" | "running" | "stopped" | "failed";

export interface Counts {
  errors: number;
  warnings: number;
  infos: number;
}

export interface StatusInfo {
  state: ServerState;
  /** From the server's `serverInfo` once it runs. */
  version?: string;
  command: string;
  source: BinarySource;
  /** Why the server failed or stopped. */
  error?: string;
  /** The kirigami.toml the server uses, if any. */
  config?: string;
  /** The profile kirigami.toml extends, else the default. */
  profile: string;
  /** The active editor's file, if kirigami checks it. */
  file?: { name: string; counts: Counts };
  /** All findings kirigami published so far. */
  workspace: { files: number; counts: Counts };
}

/** The commands the hover may run; the hover trusts only these. */
export const HOVER_COMMANDS = [
  "kirigami.restartServer",
  "kirigami.showOutput",
  "kirigami.openConfig",
  "kirigami.showProblems",
  "kirigami.lintWorkspace",
];

export function total(c: Counts): number {
  return c.errors + c.warnings + c.infos;
}

function plural(n: number, word: string): string {
  return `${n} ${word}${n === 1 ? "" : "s"}`;
}

export function describeCounts(c: Counts): string {
  if (total(c) === 0) {
    return "no findings";
  }
  const parts: string[] = [];
  if (c.errors) parts.push(plural(c.errors, "error"));
  if (c.warnings) parts.push(plural(c.warnings, "warning"));
  if (c.infos) parts.push(plural(c.infos, "info"));
  return parts.join(", ");
}

/** The kirigami logo from the extension's icon font (package.json `contributes.icons`). */
export const LOGO = "$(kirigami-logo)";

/**
 * The item's text: the logo while the server runs, else the state; then the
 * active file's findings with the icon of their worst severity.
 */
export function statusText(info: StatusInfo): string {
  switch (info.state) {
    case "starting":
      return "$(sync~spin) kirigami";
    case "failed":
      return "$(error) kirigami";
    case "stopped":
      return "$(circle-slash) kirigami";
    case "running": {
      const c = info.file?.counts;
      if (!c || total(c) === 0) {
        return `${LOGO} kirigami`;
      }
      return `${LOGO} kirigami ${c.errors ? "$(error)" : c.warnings ? "$(warning)" : "$(info)"} ${total(c)}`;
    }
  }
}

const STATE_LABEL: Record<ServerState, string> = {
  starting: "$(sync~spin) starting",
  running: "$(pass) running",
  stopped: "$(circle-slash) stopped",
  failed: "$(error) not running",
};

const SOURCE_LABEL: Record<BinarySource, string> = {
  setting: "from the kirigami.path setting",
  bundled: "shipped with the extension",
  path: "from PATH",
};

/** Inline code that survives backticks in paths. */
function code(text: string): string {
  return text.includes("`") ? `\`\` ${text} \`\`` : `\`${text}\``;
}

/** Markdown text that cannot be read as markup or a link. */
function escape(text: string): string {
  return text.replace(/[\\`*_{}[\]()#+\-.!|<>]/g, "\\$&");
}

/** The hover: a Markdown summary with command links. */
export function statusTooltip(info: StatusInfo): string {
  const lines: string[] = [];
  const version = info.version ? ` ${escape(info.version)}` : "";
  lines.push(`**kirigami**${version} · ${STATE_LABEL[info.state]}`);
  if (info.error && (info.state === "failed" || info.state === "stopped")) {
    lines.push(`$(warning) ${escape(info.error)}`);
  }
  lines.push("---");
  if (info.file) {
    lines.push(`$(file) ${code(info.file.name)}: ${describeCounts(info.file.counts)}`);
  }
  const ws = info.workspace;
  lines.push(
    total(ws.counts) === 0
      ? "$(files) Checked files: no findings"
      : `$(files) Checked files: ${describeCounts(ws.counts)} in ${plural(ws.files, "file")} · [Show problems](command:kirigami.showProblems)`,
  );
  lines.push(
    info.config
      ? `$(settings-gear) ${code(info.config)}, profile ${code(info.profile)} · [Open](command:kirigami.openConfig)`
      : `$(settings-gear) No kirigami.toml, profile ${code(info.profile)}`,
  );
  lines.push(`$(terminal) ${code(info.command)} (${SOURCE_LABEL[info.source]})`);
  lines.push("---");
  lines.push(
    "[$(checklist) Lint workspace](command:kirigami.lintWorkspace) · [$(debug-restart) Restart server](command:kirigami.restartServer) · [$(output) Show output](command:kirigami.showOutput)",
  );
  // a paragraph each; "---" between paragraphs renders as a rule
  return lines.join("\n\n");
}

/** The profile a kirigami.toml extends (`extends = "clean"`), else the default. */
export function profileOf(toml: string | undefined): string {
  const m = toml?.match(/^\s*extends\s*=\s*["']([^"']+)["']/m);
  return m ? m[1] : "recommended";
}
