# Contributing to kirigami

Read [AGENTS.md](AGENTS.md) first; its rules apply to people and agents alike.

## Workflow

1. Every piece of work starts with an issue (templates: bug, difference from abaplint, rule, feature), with exactly one `type:` label, at least one `area:` label and a milestone.
2. One branch per issue, one PR per branch. The PR closes its issue (`Closes #123`).
3. If behaviour or structure changes, the same PR updates [PRD.md](PRD.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [DESIGN.md](DESIGN.md).
4. PRs are squash-merged once CI is green, with the commit message set explicitly (see below).

## korsai

Next to Clippy, CI runs [korsai](https://github.com/PfauLabs/korsai), a linter for whole workspaces (job `korsai`, rules in `Cargo.toml`). To run it yourself, install it and call `korsai check`. When a finding does not apply, say why in the line above it: `// korsai-ignore[<rule>]: <reason>`.

## Commits and PR titles

Commit messages, PR titles and PR descriptions are written in English. The PR title becomes the commit on `main` and feeds release-please. The squash commit's body is the PR description as readable plain text: without the attribution block at the top (the HTML comment and the italic "Requested by" line) and without Markdown links, set explicitly when merging, for example with `gh pr merge --squash --subject "<PR title> (#<number>)" --body "<text>"`. The PR description itself stays as it is. The title is a [Conventional Commit](https://www.conventionalcommits.org/en/): `type(scope): what changes`, in the imperative mood, for example `feat(rules): add rule keyword_case`.

| Type | When | In the changelog |
|---|---|---|
| `feat` | New feature or rule | yes |
| `fix` | Bug fix, including wrong findings | yes |
| `perf` | Faster, without a change in behaviour | yes |
| `refactor`, `test`, `docs`, `build`, `ci`, `chore` | Everything else | no |

Scopes: `syntax`, `parser`, `semantic`, `rules`, `engine`, `cli`, `lsp`, `mcp`, `wasm`, `site`, `vscode`, `action`, `xtask`, `prd`, `arch`, `design`, `adr`, `agents`, `release`, `deps`, `deps-dev`, `main`. A breaking change gets a `!` after the scope.

## Customer code

No customer code in the repository, not in issues or fixtures either. Examples are written by hand or come from public repositories with a clear licence.
