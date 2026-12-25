<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-lockup-dark.svg">
    <img src="docs/assets/logo-lockup.svg" alt="kirigami" height="72">
  </picture>
</h1>

**A quick cut through your ABAP code.**<br>
A linter for ABAP and the CDS family, written in Rust, with abaplint's rules as its model. The sibling of [origami](https://github.com/nimble-123/origami): origami folds code into shape, kirigami cuts out the trouble spots.

[![CI](https://github.com/nimble-123/kirigami/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nimble-123/kirigami/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/nimble-123/kirigami?color=9A4F00)](https://github.com/nimble-123/kirigami/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-9A4F00)](#license)
[![Rust 2024](https://img.shields.io/badge/Rust-2024-1A1B26?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![ABAP and CDS](https://img.shields.io/badge/ABAP%20%2B%20CDS-SAP__BASIS%207.50%20to%208.16-1A1B26)](#supported-files)
[![Rules: 254](https://img.shields.io/badge/rules-254-9A4F00)](docs/rules/README.md)
[![Homebrew](https://img.shields.io/badge/brew-nimble--123%2Ftap-9A4F00?logo=homebrew&logoColor=white)](#install)
[![crates.io](https://img.shields.io/crates/v/abap-kirigami?color=9A4F00&logo=rust&logoColor=white&label=crates.io)](https://crates.io/crates/abap-kirigami)
[![Open VSX](https://img.shields.io/open-vsx/v/nimble-123/kirigami?color=9A4F00&label=Open%20VSX)](https://open-vsx.org/extension/nimble-123/kirigami)

[Website and playground](https://nimble-123.github.io/kirigami/) · [Why kirigami](#why-kirigami) · [Install](#install) · [Use](#use) · [Rules](#rules) · [Integrations](#integrations) · [How it works](#how-it-works) · [Documentation](#documentation) · [License](#license)

</div>

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/check-demo-dark.svg">
  <img alt="kirigami src/ on an ABAP class: four findings in the style of rustc. implement_methods reports the missing method reset, preferred_compare_operator the EQ, unreachable_code the assignment after RETURN and obsolete_statement the MOVE. For three findings a help line names the available fix. At the end: 2 errors, 2 warnings in 1 file." src="docs/assets/check-demo.svg" width="680">
</picture>

</div>

## Why kirigami

- **Fast.** The public corpus of 4,933 files and 517,000 lines of ABAP and CDS runs through all rules in about 0.7 s, process start-up included (release build, 4 cores). Lexing, parsing and rules run in parallel per file.
- **Familiar rules.** Rule IDs, options and messages follow abaplint, and the profiles follow [abaplint-clean-code](https://github.com/mbtools/abaplint-clean-code). `kirigami import` turns an existing `abaplint.json` into a `kirigami.toml`. Where kirigami deliberately differs, [docs/rules/](docs/rules/README.md#abweichungen-von-abaplint) says so.
- **A full syntax tree.** A lossless, error-tolerant parser for ABAP and the CDS family (DDLS, DDLX, DCL, BDEF, SRVD) gives every rule the whole tree. A file with a syntax error is still checked; the error is a finding with its exact position.
- **Fixes what is safe to fix.** `kirigami fix` applies the rules' fixes and is idempotent: a second run changes nothing. `kirigami fix --diff` shows beforehand what would change.
- **Wherever code is written.** The terminal, VS Code through a language server, a GitHub Action with annotations, SARIF for code scanning and an MCP server for AI agents, all in the same binary.

## Features

| | |
| --- | --- |
| **ABAP** | Classes, interfaces, reports, function groups, dynpro flow logic; S/4HANA from SAP_BASIS 7.50, Standard ABAP and ABAP Cloud. |
| **CDS and RAP** | Data definitions, metadata extensions, access controls, behavior definitions and service definitions are parsed and checked. |
| **Output** | `pretty` (like rustc), `compact` (one line per finding), `json`, `sarif`, `github` (annotations) and `agent` (compact, with a next step). |
| **Configuration** | `kirigami.toml` with the profiles `recommended`, `clean` and `all`, options and severity per rule, gitignore-style excludes; `.gitignore` is respected. |
| **Suppression** | Pragmas and pseudo comments, as in abaplint. |
| **Dependencies** | SAP standard objects as a folder or Git repository in `kirigami.toml`; without them, unknown objects are not errors. |
| **Fixes** | `kirigami fix` on the command line, quick fixes and "Fix all" in VS Code, the `fix` tool in the MCP server. |
| **Project model** | `kirigami model` writes facts about a repository as JSON for tools and agents: objects and packages, per-method metrics, references (calls, inheritance, database access, RFC), CDS and access-control facts, reachability from entry points and authority-check coverage. |

## Install

```sh
brew install nimble-123/tap/kirigami   # macOS and Linux
cargo install abap-kirigami            # any platform with Rust
```

The [release page](https://github.com/nimble-123/kirigami/releases/latest) has binaries for macOS, Linux (glibc and musl) and Windows, each with a `.sha256`, an SBOM, and the VS Code extension as a `.vsix` per platform.

> [!NOTE]
> The macOS binaries are not notarized yet. macOS stops a binary downloaded with a browser on its first start, without a message. Prefer `brew install nimble-123/tap/kirigami`, `gh release download` or `curl`, which do not mark the file; for a browser download, run `xattr -d com.apple.quarantine <file>` once.

The VS Code extension is on [Open VSX](https://open-vsx.org/extension/nimble-123/kirigami) (VSCodium, Cursor, Windsurf and other editors that use Open VSX). It is not on the Visual Studio Marketplace yet; for VS Code itself, install the `.vsix` from the release page with *Extensions: Install from VSIX…*.

To build from source, use the Rust version from `rust-toolchain.toml` (rustup installs it automatically):

```sh
git clone https://github.com/nimble-123/kirigami
cd kirigami
cargo install --path crates/kirigami_cli    # installs the kirigami binary
```

## Use

```sh
kirigami                        # current directory, with kirigami.toml or the recommended profile
kirigami src/ --format compact  # one line per finding
kirigami --format sarif > kirigami.sarif
kirigami --format agent         # compact, with a next step, for AI agents
kirigami --format abaplint      # abaplint's JSON, for tools built on abaplint
kirigami fix                    # apply safe fixes
kirigami fix --diff             # only show what would change
kirigami import abaplint.json   # kirigami.toml from an existing abaplint.json
kirigami rules                  # all rules with group, severity and profiles
kirigami rules line_length      # documentation and default configuration of one rule
kirigami model > model.json     # machine-readable project model (docs/schema/model.schema.json)
kirigami model --changed-since origin/main --cache-dir .kirigami-cache
cat zcl_foo.clas.abap | kirigami --stdin-filepath zcl_foo.clas.abap
```

Configuration, searched upwards from the first path. Without a `kirigami.toml`, an `abaplint.json` found there is imported once: kirigami writes the `kirigami.toml` beside it (as `kirigami import` would, with what it cannot carry over as comments) and uses it from then on; `--no-abaplint-config` skips this, and `--config abaplint.json` reads it without writing anything. With `--strict-import` (also for `kirigami import`), settings that kirigami cannot carry over are an error (exit code 2) instead of a warning, and nothing is written, so a CI gate can refuse a configuration it cannot honor. JSON and SARIF findings carry a `fingerprint` that stays the same when lines are added above them, for baselines. The `json` and `model` outputs are versioned and described by JSON Schemas in [docs/schema/](docs/schema/README.md); within a `version`, fields are only added.

```toml
# kirigami.toml
extends = "clean"               # recommended | clean | all
paths = ["src"]                 # what to check without paths on the command line
exclude = ["src/generated/"]
no_issues = ["src/zlegacy.fugr.*"]  # read and known, but no findings

[rules.line_length]
length = 100
severity = "warning"
```

`kirigami fix --diff` on the class from the picture above:

```diff
 CLASS zcl_demo IMPLEMENTATION.
+  METHOD reset.
+    RETURN. " todo, implement method
+  ENDMETHOD.
   METHOD run.
     DATA lv_total TYPE i.
-    IF iv_count EQ 0.
+    IF iv_count = 0.
       RETURN.
       lv_total = 1.
     ENDIF.
-    MOVE iv_count TO lv_total.
+    lv_total = iv_count.
```

## Rules

254 rules, each in its own file, among them every rule of the abaplint-clean-code profile "clean" that current abaplint still has. The full list with profiles and differences from abaplint is in [docs/rules/README.md](docs/rules/README.md), and the catalog of all abaplint rules, kirigami's model, in [docs/rules/abaplint-catalog.md](docs/rules/abaplint-catalog.md).

| Group | Rules |
| --- | --- |
| Syntax | `aff_and_xml`, `allowed_object_naming`, `bdef_check_syntax`, `bdef_parser_error`, `begin_end_names` (fix), `cds_check_syntax`, `cds_parser_error`, `check_ddic`, `check_include`, `check_transformation_exists`, `cloud_types`, `dynpro_checks`, `function_parameter_type`, `global_class`, `identical_form_names`, `implement_methods` (fix), `inline_data_old_versions`, `invalid_date_literal`, `literal_exceeds_target`, `local_testclass_consistency`, `main_file_contents`, `message_exists`, `method_implemented_twice`, `mix_returning`, `no_comments_between_methods`, `no_mandt_in_database_operations`, `parser_bad_exceptions`, `parser_error`, `parser_missing_space`, `range_row_values`, `sql_escape_host_variables` (fix), `superclass_final`, `uncaught_exception`, `unknown_types`, `xml_bom`, `xml_consistency` |
| Styleguide | `abapdoc`, `align_parameters` (fix), `avoid_use` (fix), `call_transaction_authority_check`, `change_if_to_case`, `check_comments`, `clear_exporting_parameters`, `commented_code` (fix), `constant_classes`, `constructor_visibility_public`, `contains_tab` (fix), `else_after_all_returns` (fix), `empty_line_in_statement` (fix), `empty_structure`, `exit_or_check` (fix), `expand_macros`, `exporting` (fix), `functional_writing` (fix), `if_in_if` (fix), `keep_single_parameter_on_one_line` (fix), `keyword_case` (fix), `line_break_multiple_parameters` (fix), `line_length`, `line_only_punc` (fix), `max_one_statement` (fix), `method_length`, `nesting`, `no_chained_assignment` (fix), `no_inline_in_optional_branches`, `no_prefixes`, `no_public_attributes`, `obsolete_statement` (fix), `omit_parameter_name` (fix), `omit_receiving` (fix), `prefer_abap_bool` (fix), `prefer_abap_bool_values` (fix), `prefer_corresponding`, `prefer_inline` (fix), `prefer_inline_cast` (fix), `prefer_insert_into_table` (fix), `prefer_is_not` (fix), `prefer_pragmas`, `prefer_raise_exception_new` (fix), `prefer_returning_to_exporting`, `prefer_string_template` (fix), `prefer_xsdbool` (fix), `prefix_is_current_class` (fix), `reduce_procedural_code`, `space_before_dot` (fix), `start_at_tab`, `static_call_via_instance`, `unnecessary_loop_guard` (fix), `use_bool_expression` (fix), `use_class_based_exceptions`, `use_line_exists`, `use_message_class`, `use_new` (fix) |
| Naming | `cds_association_name`, `cds_naming`, `class_attribute_names`, `function_module_parameter_names`, `local_class_naming`, `local_variable_names`, `macro_naming`, `method_overwrites_builtin`, `method_parameter_names`, `names_no_dash`, `object_naming`, `selection_screen_naming`, `types_naming` |
| Whitespace | `align_pseudo_comments` (fix), `align_type_expressions` (fix), `colon_missing_space` (fix), `double_space` (fix), `final_newline` (fix), `in_statement_indentation` (fix), `indentation` (fix), `line_break_style`, `max_one_method_parameter_per_line` (fix), `newline_between_methods` (fix), `sequential_blank` (fix), `space_before_colon` (fix), `whitespace_end` (fix), `xml_indentation` (fix) |
| Performance | `db_operation_in_loop`, `index_completely_contained`, `select_performance`, `sequential_read_sorted`, `slow_parameter_passing` (fix), `unsecure_fae` |
| Security | `dangerous_statement`, `forbidden_kernel_write`, `no_dynamic_stuff` |
| Upport | `cds_legacy_view`, `strict_sql` (fix) |
| Other | `7bit_ascii`, `abapdoc_empty`, `abapdoc_html_tag`, `abapdoc_leading_at`, `abapdoc_parameter_names`, `abapdoc_short_link` (fix), `abapdoc_shorttext_length`, `add_test_attributes`, `alias_never_reassigned` (fix), `allowed_object_types`, `ambiguous_statement`, `begin_single_include`, `boolean_flag_via_if` (fix), `bound_check_after_create` (fix), `cast_via_generic_reference` (fix), `catch_and_raise`, `cds_comment_style`, `cds_field_order`, `chain_mainly_declarations` (fix), `changing_sorted_line`, `character_field_literal_blanks` (fix), `check_abstract`, `check_subrc` (fix), `check_text_elements`, `classic_exceptions_overlap`, `clear_after_declaration` (fix), `clear_before_overwrite` (fix), `constant_condition` (fix), `copy_chain` (fix), `copy_of_initial_variable` (fix), `cyclic_oo`, `cyclomatic_complexity`, `definitions_in_module`, `definitions_top` (fix), `delete_index_in_loop`, `description_empty`, `dynamic_where_empty`, `easy_to_find_messages`, `empty_event`, `empty_statement` (fix), `field_symbol_never_assigned`, `fm_global_parameters_obsolete`, `forbidden_addition`, `forbidden_identifier`, `forbidden_pseudo_and_pragma` (fix), `forbidden_statement`, `forbidden_types`, `forbidden_void_type`, `form_tables_obsolete`, `fully_type_constants`, `fully_type_itabs`, `function_module_recommendations`, `generic_regex`, `identical_conditions`, `identical_contents`, `identical_descriptions`, `identical_move`, `implicit_start_of_selection`, `importing_reference_escapes`, `inline_generic_source` (fix), `inline_packed_computation`, `intf_referencing_clas`, `invalid_table_index` (fix), `is_assigned_in_loop` (fix), `loop_target_misuse`, `many_parentheses` (fix), `modify_key_only_table`, `modify_only_own_db_tables`, `msag_consistency`, `no_aliases`, `no_exclamation_escape` (fix), `no_external_form_calls`, `no_macros`, `no_yoda_conditions`, `nrob_consistency`, `omit_preceding_zeros` (fix), `pragma_style` (fix), `prefer_raise_message`, `preferred_compare_operator` (fix), `preferred_parameter_ignored` (fix), `reduce_string_templates`, `redundant_cast` (fix), `redundant_conversion` (fix), `release_idoc`, `remove_descriptions`, `rfc_error_handling`, `select_add_order_by`, `select_single_full_key` (fix), `selection_screen_texts_missing`, `short_case`, `sicf_consistency`, `single_use_expression_temp` (fix), `smim_consistency`, `sort_empty_key` (fix), `sort_required`, `sql_value_conversion`, `stale_subrc`, `subrc_after_assign` (fix), `superfluous_value`, `suspicious_loop`, `sy_modification`, `sy_read_restriction`, `sy_tabix_after_read`, `tabl_enhancement_category`, `tables_declared_locally`, `try_cast_empty_catch` (fix), `try_without_catch`, `type_form_parameters`, `unhandled_classic_exception`, `unit_test_assertions`, `unnecessary_chaining` (fix), `unnecessary_continue` (fix), `unnecessary_copy` (fix), `unnecessary_pragma` (fix), `unnecessary_return` (fix), `unreachable_code`, `unused_ddic`, `unused_macros` (fix), `unused_methods` (fix), `unused_types` (fix), `unused_variables` (fix), `when_others_last`, `wrong_abapdoc_position` (fix) |

## Integrations

<details>
<summary><strong>VS Code</strong></summary>

The extension in [editors/vscode](editors/vscode/README.md) ships the binary for its platform and starts `kirigami --lsp`. Findings appear as you type, quick fixes come from the rules, and "Fix all" runs on save:

```json
"editor.codeActionsOnSave": { "source.fixAll.kirigami": "explicit" }
```

</details>

<details>
<summary><strong>GitHub Action</strong></summary>

```yaml
# .github/workflows/kirigami.yml
on: [pull_request]
permissions: { contents: read, security-events: write }
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: nimble-123/kirigami@v0.1.0
        with:
          paths: src
          sarif: kirigami.sarif            # optional, for code scanning
          fail-on: error                   # error | warning | info | never
```

Findings appear as annotations in the pull request. Options: [action.yml](action.yml).

</details>

<details>
<summary><strong>AI agents</strong></summary>

```sh
claude mcp add kirigami -- kirigami --mcp
```

The MCP server offers `check` (findings for files, folders or source text), `fix`, `model` (the project model), `rules` and `rule`. Without MCP, `--format agent` gives a compact output that ends with the next step.

</details>

## How it works

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/ablauf-dark.svg">
    <img alt="Flow of a lint run: find files and kirigami.toml, lex and parse each file in parallel, build a registry of all objects and their dependencies, apply the rules in one pass per tree, filter by pragmas, pseudo comments and excludes, and output: terminal, JSON, SARIF, LSP, MCP, fixes." src="docs/assets/ablauf.svg" width="860">
  </picture>
</div>

- **Lossless lexer.** Every byte of the input is a token or trivia (whitespace, comment). The file can be restored from them exactly, and fixes change only what they are meant to change. The lexers live in the crate [abap-syntax](crates/abap_syntax/README.md), which the formatter origami uses too ([ADR 0001](docs/adr/0001-gemeinsame-syntax-basis-mit-origami.md)).
- **Error-tolerant parser.** A grammar table for ABAP and dedicated parsers for the CDS dialects; the tree is complete even with syntax errors.
- **Semantics.** abapGit file names, objects and their parts (such as a class's `locals_imp`), and a registry of all objects in the project, so that rules can check across files.
- **Rules at compile time.** Each rule is one file and is registered at build time ([ADR 0002](docs/adr/0002-regeln-zur-compile-zeit.md)); fixtures per rule pin findings and fixes.
- **Tested on real code.** CI runs the lexer, the parser, all rules and all fixes over a public corpus of ten open-source repositories: lossless, without a crash, and a second fix run changes nothing. Plus fuzzing, whole-workspace checks with [korsai](https://github.com/PfauLabs/korsai) and an API check of `abap-syntax`.

The building blocks in detail: [ARCHITECTURE.md](ARCHITECTURE.md) and [DESIGN.md](DESIGN.md).

## Supported files

| abapGit file | Language |
|---|---|
| `*.clas.abap` (also `locals_def`, `locals_imp`, `testclasses`, `macros`), `*.intf.abap` | ABAP |
| `*.prog.abap`, `*.fugr.*.abap` | ABAP (reports, function groups) |
| `*.screen_<nr>.abap` | Dynpro flow logic |
| `*.ddls.asddls` | CDS data definitions |
| `*.ddlx.asddlxs` | Metadata extensions |
| `*.dcls.asdcls` | Access controls |
| `*.bdef.asbdef` | Behavior definitions |
| `*.srvd.srvdsrv` | Service definitions |

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
korsai check               # whole-workspace checks, as in CI (see CONTRIBUTING.md)
cargo xtask corpus fetch   # download the public corpus into corpus/repos/
cargo xtask corpus lex     # lexer over the corpus: lossless, no errors, time
cargo xtask corpus parse   # parser over the corpus: lossless, no syntax errors, time
cargo xtask corpus lint    # all rules over the corpus: no internal_error, findings and time per rule
cargo xtask corpus fix     # safe fixes over the corpus: a second run changes nothing
python3 docs/demo/build.py # regenerate the terminal picture in this README (after cargo build --release)
```

Specification-driven, see [AGENTS.md](AGENTS.md): every piece of work starts with a GitHub issue in a milestone, and every PR keeps PRD, ARCHITECTURE and DESIGN up to date when behaviour or structure changes. The documents hold no history and no backlog. Commit messages and PR titles are in English; the specification documents are in German.

## Documentation

| Document | Contents |
|---|---|
| [PRD.md](PRD.md) | Product requirements: problem, audiences, goals, requirements, scope |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architecture following arc42 |
| [DESIGN.md](DESIGN.md) | Technical design: components, data models, interfaces |
| [docs/adr/](docs/adr/) | Architecture decision records, referenced from arc42 chapter 9 |
| [docs/rules/](docs/rules/) | kirigami's rules with their differences from abaplint, and the rule catalog (abaplint as the model) |
| [docs/diagrams/](docs/diagrams/) | Diagrams, all made with the diagram-design skill |
| [docs/schema/](docs/schema/README.md) | JSON Schemas of the `json` and `model` outputs, compatibility policy |
| [docs/model/statement-kinds.md](docs/model/statement-kinds.md) | Statement kind names of the model's statement stream |
| [docs/testing/corpus.md](docs/testing/corpus.md) | Public test corpus |
| [docs/brand.md](docs/brand.md) | Logo: idea, files, colours, rules |
| [docs/releasing.md](docs/releasing.md) | Release process, channels and secrets |
| [AGENTS.md](AGENTS.md) | Rules for AI agents |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Workflow, PR titles, labels |
| [SECURITY.md](SECURITY.md) | Reporting vulnerabilities |

## License

MIT, see [LICENSE](LICENSE). The rules follow [abaplint](https://github.com/abaplint/abaplint) (MIT) in content; kirigami's code is its own.
