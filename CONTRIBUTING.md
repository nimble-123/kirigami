# Contributing to kirigami

Read [AGENTS.md](AGENTS.md) first; its rules apply to people and agents alike.

## Workflow

1. Every piece of work starts with an issue (templates: bug, difference from abaplint, rule, feature), with exactly one `type:` label, at least one `area:` label and a milestone.
2. One branch per issue, one PR per branch. The PR closes its issue (`Closes #123`).
3. If behaviour or structure changes, the same PR updates [PRD.md](PRD.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [DESIGN.md](DESIGN.md).
4. PRs are squash-merged once CI is green.

## Commits and PR titles

Commit messages, PR titles and PR descriptions are written in English. The PR title becomes the commit on `main` and feeds release-please, and the PR description becomes its body. The title is a [Conventional Commit](https://www.conventionalcommits.org/en/): `type(scope): what changes`, in the imperative mood, for example `feat(rules): add rule keyword_case`.

| Type | When | In the changelog |
|---|---|---|
| `feat` | New feature or rule | yes |
| `fix` | Bug fix, including wrong findings | yes |
| `perf` | Faster, without a change in behaviour | yes |
| `refactor`, `test`, `docs`, `build`, `ci`, `chore` | Everything else | no |

Scopes: `syntax`, `parser`, `semantic`, `rules`, `engine`, `cli`, `lsp`, `mcp`, `wasm`, `site`, `vscode`, `action`, `xtask`, `prd`, `arch`, `design`, `adr`, `agents`, `release`, `deps`, `deps-dev`, `main`. A breaking change gets a `!` after the scope.

## Customer code

No customer code in the repository, not in issues or fixtures either. Examples are written by hand or come from public repositories with a clear licence.
