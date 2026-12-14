# Regelkatalog: abaplint als Vorlage

Stand: abaplint core 2.120.146 (`packages/core/src/rules`), 257 Regeln. Erzeugt am 2026-12-14 aus den Metadaten der Regeln.

## So gruppiert abaplint

abaplint hat keine festen Kategorien, sondern **Tags** (`RuleTag`), eine Regel kann mehrere haben: `Syntax`, `Styleguide` (relevant für den SAP-Styleguide Clean ABAP), `Naming`, `Whitespace`, `Performance`, `Security`, `Upport`/`Downport` (Sprachversionen), `Quickfix` (hat einen automatischen Fix), `SingleFile` (Regel braucht nur die eine Datei), `Experimental`, `DeprecationCandidate`.

Zusätzlich gibt es zwei technische Arten: `ABAPRule` (läuft über die Anweisungen einer Datei) und `IRule` (sieht das ganze Objekt bzw. die ganze Registry, z. B. für Prüfungen über Objektgrenzen).

Verteilung: SingleFile 177, Quickfix 93, Styleguide 61, Syntax 38, Whitespace 22, Naming 15, Upport 11, Performance 6, Security 5, Downport 2, Experimental 2.

Für die Gliederung unten bekommt jede Regel genau eine Hauptgruppe, in dieser Reihenfolge: Syntax, Styleguide, Naming, Whitespace, Performance, Security, Upport, Downport, Experimental, DeprecationCandidate. Spalten: **Clean** = im Profil [abaplint-clean-code/configs/clean](https://github.com/mbtools/abaplint-clean-code/blob/master/configs/clean/abaplint.json) aktiv, **MVP** = Vorschlag für die erste kirigami-Version.

## Referenzprofil Clean ABAP

Das Profil aktiviert 41 Regeln (Sprachversion v753, `applyUnspecifiedRules: false`). Drei davon gibt es in der aktuellen abaplint-Version nicht mehr: `breakpoint`, `check_variables`, `local_testclass_location`. Das Profil ist also etwas älter; für G1 (Ergebnisgleichheit) brauchen wir eine fest gepinnte abaplint-Version als Referenz.

## Syntax (38)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `aff_and_xml` | AFF and XML |  | IRule |  |  |
| `allowed_object_naming` | Allowed object naming | Naming, SingleFile | IRule |  |  |
| `bdef_check_syntax` | BDEF Check Syntax |  | IRule |  |  |
| `bdef_parser_error` | BDEF Parser Error | SingleFile | IRule |  |  |
| `begin_end_names` | Check BEGIN END names | Quickfix, SingleFile | ABAPRule | ✓ | ✓ |
| `cds_check_syntax` | CDS Check Syntax |  | IRule |  |  |
| `cds_parser_error` | CDS Parser Error | SingleFile | IRule |  |  |
| `check_ddic` | Check DDIC |  | IRule |  |  |
| `check_include` | Check INCLUDEs |  | IRule |  |  |
| `check_transformation_exists` | Check transformation exists |  | ABAPRule | ✓ |  |
| `cloud_types` | Check cloud types | SingleFile | IRule |  |  |
| `dynpro_checks` | Dynpro Checks |  | IRule |  |  |
| `function_parameter_type` | Function module parameter type |  | ABAPRule |  |  |
| `global_class` | Global class checks |  | ABAPRule | ✓ |  |
| `identical_form_names` | Identical FORM names |  | IRule | ✓ |  |
| `implement_methods` | Implement methods | Quickfix | ABAPRule | ✓ | ✓ |
| `inline_data_old_versions` | Inline data, old versions | SingleFile | ABAPRule | ✓ |  |
| `invalid_date_literal` | Invalid date literal |  | IRule |  |  |
| `literal_exceeds_target` | Literal exceeds its target |  | IRule |  |  |
| `local_testclass_consistency` | Local testclass consistency |  | ABAPRule |  |  |
| `main_file_contents` | Main file contents |  | IRule | ✓ |  |
| `message_exists` | Check MESSAGE exists |  | IRule | ✓ |  |
| `method_implemented_twice` | Method implemented twice | SingleFile | ABAPRule |  |  |
| `mix_returning` | Mix of returning and exporting | Styleguide, SingleFile | ABAPRule | ✓ |  |
| `no_comments_between_methods` | No comments between methods in global classes | SingleFile | ABAPRule |  |  |
| `no_mandt_in_database_operations` | No MANDT in database operations | SingleFile | ABAPRule |  |  |
| `parser_702_chaining` | Parser Error, bad chaining on 702 | SingleFile | ABAPRule |  |  |
| `parser_bad_exceptions` | Parser Error, bad EXCEPTIONS in CALL FUNCTION | SingleFile | ABAPRule |  |  |
| `parser_error` | Parser error | SingleFile | IRule | ✓ | ✓ |
| `parser_missing_space` | Parser Error, missing space | Whitespace, SingleFile | ABAPRule |  |  |
| `range_row_values` | Range row values |  | IRule |  |  |
| `sql_escape_host_variables` | Escape SQL host variables | Upport, Styleguide, Quickfix | ABAPRule |  |  |
| `superclass_final` | Super class final |  | ABAPRule | ✓ |  |
| `uncaught_exception` | Uncaught Exception |  | ABAPRule |  |  |
| `unhandled_classic_exception` | Unhandled classic exception |  | ABAPRule |  |  |
| `unknown_types` | Unknown types |  | IRule |  |  |
| `xml_bom` | XML UTF-8 byte order mark | Quickfix | IRule |  |  |
| `xml_consistency` | XML consistency | Naming | IRule |  |  |

## Styleguide (59)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `abapdoc` | Check abapdoc | SingleFile | ABAPRule |  |  |
| `align_parameters` | Align Parameters | SingleFile, Whitespace, Quickfix | ABAPRule |  |  |
| `avoid_use` | Avoid use of certain statements | SingleFile | ABAPRule | ✓ |  |
| `call_transaction_authority_check` | Call Transaction Authority-Check | SingleFile, Security | ABAPRule |  |  |
| `change_if_to_case` | Change IF to CASE | SingleFile | ABAPRule |  |  |
| `check_comments` | Check Comments | SingleFile | ABAPRule |  |  |
| `clear_exporting_parameters` | Clear EXPORTING parameters |  | IRule |  |  |
| `commented_code` | Find commented code | Quickfix, SingleFile | ABAPRule | ✓ |  |
| `constant_classes` | Validate constant classes |  | IRule |  |  |
| `constructor_visibility_public` | Check constructor visibility is public | SingleFile | IRule | ✓ |  |
| `contains_tab` | Code contains tab | Whitespace, Quickfix, SingleFile | ABAPRule |  |  |
| `easy_to_find_messages` | Easy to find messages |  | IRule |  |  |
| `else_after_all_returns` | Else after all returns | SingleFile, Quickfix | ABAPRule |  |  |
| `empty_line_in_statement` | Find empty lines in statements | Quickfix, Whitespace, SingleFile | ABAPRule | ✓ |  |
| `empty_structure` | Find empty blocks | SingleFile | ABAPRule | ✓ |  |
| `exit_or_check` | Find EXIT or CHECK outside loops | SingleFile, Quickfix | ABAPRule |  |  |
| `expand_macros` | Expand Macros | Quickfix, Upport | ABAPRule |  |  |
| `exporting` | EXPORTING can be omitted | Quickfix, SingleFile | ABAPRule | ✓ |  |
| `functional_writing` | Use functional writing | Quickfix, SingleFile | ABAPRule | ✓ |  |
| `if_in_if` | IF in IF | SingleFile, Quickfix | ABAPRule | ✓ |  |
| `keep_single_parameter_on_one_line` | Keep single parameters on one line | Whitespace, SingleFile, Quickfix | ABAPRule |  |  |
| `keyword_case` | Keyword case | SingleFile, Quickfix | ABAPRule |  |  |
| `line_break_multiple_parameters` | Line break multiple parameters | Whitespace, Quickfix, SingleFile | ABAPRule |  |  |
| `line_length` | Line length | SingleFile | ABAPRule | ✓ | ✓ |
| `line_only_punc` | Line containing only punctuation | Quickfix, SingleFile | ABAPRule |  |  |
| `max_one_statement` | Max one statement per line | Quickfix, SingleFile | ABAPRule | ✓ |  |
| `method_length` | Method/Form/Function Module Length | SingleFile | IRule | ✓ | ✓ |
| `method_overwrites_builtin` | Method name overwrites builtin function | Naming, SingleFile | ABAPRule |  |  |
| `nesting` | Check nesting depth | SingleFile | ABAPRule | ✓ |  |
| `no_chained_assignment` | No chained assignment | SingleFile, Quickfix | ABAPRule |  |  |
| `no_inline_in_optional_branches` | Don't declare inline in optional branches | SingleFile | ABAPRule |  |  |
| `no_prefixes` | No Prefixes | SingleFile | ABAPRule |  |  |
| `no_public_attributes` | No public attributes | SingleFile | ABAPRule |  |  |
| `obsolete_statement` | Obsolete statements | SingleFile, Quickfix | ABAPRule | ✓ | ✓ |
| `omit_parameter_name` | Omit parameter name | Quickfix | IRule |  |  |
| `omit_receiving` | Omit RECEIVING | SingleFile, Quickfix | ABAPRule |  |  |
| `prefer_abap_bool` | Prefer abap_bool | SingleFile, Quickfix | ABAPRule |  |  |
| `prefer_abap_bool_values` | Prefer abap_true and abap_false | SingleFile, Quickfix | ABAPRule |  |  |
| `prefer_corresponding` | Prefer corresponding( ) to MOVE-CORRESPONDING | SingleFile, Upport | ABAPRule |  |  |
| `prefer_inline` | Prefer Inline Declarations | Upport, Experimental, Quickfix | IRule |  |  |
| `prefer_inline_cast` | Prefer Inline CAST | Quickfix, SingleFile | IRule |  |  |
| `prefer_insert_into_table` | Prefer INSERT INTO TABLE over APPEND | SingleFile, Quickfix | ABAPRule |  |  |
| `prefer_is_not` | Prefer IS NOT to NOT IS | Quickfix, SingleFile | ABAPRule |  |  |
| `prefer_pragmas` | prefer pragmas over pseudo comments  | SingleFile | ABAPRule |  |  |
| `prefer_raise_exception_new` | Prefer RAISE EXCEPTION NEW to RAISE EXCEPTION TYPE | SingleFile, Quickfix, Upport | ABAPRule |  |  |
| `prefer_returning_to_exporting` | Prefer RETURNING to EXPORTING | SingleFile | ABAPRule |  |  |
| `prefer_string_template` | Prefer string template over && | SingleFile, Quickfix | ABAPRule |  |  |
| `prefer_xsdbool` | Prefer xsdbool over boolc | Upport, Quickfix, SingleFile | ABAPRule |  |  |
| `prefix_is_current_class` | Prefix is current class | Quickfix, SingleFile | ABAPRule |  |  |
| `reduce_procedural_code` | Reduce procedural code | SingleFile | ABAPRule |  |  |
| `space_before_dot` | Space before dot | Whitespace, Quickfix, SingleFile | ABAPRule |  |  |
| `start_at_tab` | Start at tab | Whitespace, SingleFile | ABAPRule |  |  |
| `static_call_via_instance` | Static call via instance variable |  | ABAPRule |  |  |
| `unnecessary_loop_guard` | Unnecessary loop guard | SingleFile, Quickfix | ABAPRule |  |  |
| `use_bool_expression` | Use boolean expression | Upport, Quickfix, SingleFile | ABAPRule |  |  |
| `use_class_based_exceptions` | Use class based exceptions | SingleFile | ABAPRule |  |  |
| `use_line_exists` | Use line_exists | Upport, SingleFile | ABAPRule |  |  |
| `use_message_class` | Use message class | SingleFile | ABAPRule |  |  |
| `use_new` | Use NEW | Upport, Quickfix, SingleFile | ABAPRule | ✓ |  |

## Naming (12)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `cds_association_name` | CDS Association Name | SingleFile | IRule |  |  |
| `cds_naming` | CDS Naming | SingleFile | IRule |  |  |
| `class_attribute_names` | Class attributes naming | SingleFile | ABAPRule |  |  |
| `function_module_parameter_names` | Function module parameter naming conventions | SingleFile | IRule |  |  |
| `local_class_naming` | Local class naming conventions | SingleFile | ABAPRule |  |  |
| `local_variable_names` | Local variable naming conventions | SingleFile | ABAPRule |  |  |
| `macro_naming` | Macro naming conventions | SingleFile | ABAPRule |  |  |
| `method_parameter_names` | Method parameter naming conventions | SingleFile | IRule |  |  |
| `names_no_dash` | No dashes in FORM and DATA names | SingleFile | ABAPRule |  |  |
| `object_naming` | Object naming conventions |  | IRule |  |  |
| `selection_screen_naming` | Selection screen naming conventions | SingleFile | ABAPRule |  |  |
| `types_naming` | TYPES naming conventions | SingleFile | ABAPRule |  |  |

## Whitespace (14)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `align_pseudo_comments` | Align pseudo comments | SingleFile, Quickfix | ABAPRule |  |  |
| `align_type_expressions` | Align TYPE expressions | SingleFile, Quickfix | ABAPRule |  |  |
| `colon_missing_space` | Colon missing space | Quickfix, SingleFile | ABAPRule |  |  |
| `double_space` | Double space | Quickfix, SingleFile | ABAPRule |  |  |
| `final_newline` | Final newline | Quickfix, SingleFile | IRule |  |  |
| `in_statement_indentation` | In-statement indentation | Quickfix, SingleFile | ABAPRule |  |  |
| `indentation` | Indentation | Quickfix, SingleFile | ABAPRule | ✓ |  |
| `line_break_style` | Makes sure line breaks are consistent | SingleFile | IRule |  |  |
| `max_one_method_parameter_per_line` | Max one method parameter definition per line | SingleFile, Quickfix | ABAPRule |  |  |
| `newline_between_methods` | New line between methods | Quickfix, SingleFile | ABAPRule |  |  |
| `sequential_blank` | Sequential blank lines | Quickfix, SingleFile | ABAPRule | ✓ | ✓ |
| `space_before_colon` | Space before colon | SingleFile, Quickfix | ABAPRule |  |  |
| `whitespace_end` | Whitespace at end of line | Quickfix, SingleFile | IRule |  |  |
| `xml_indentation` | XML indentation | Quickfix, SingleFile | IRule |  |  |

## Performance (6)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `db_operation_in_loop` | Database operation in loop | SingleFile | ABAPRule |  |  |
| `index_completely_contained` | Check if database table indexes are completely contained | SingleFile | IRule |  |  |
| `select_performance` | SELECT performance | SingleFile | IRule |  |  |
| `sequential_read_sorted` | Sequential read on a sorted table | SingleFile | IRule |  |  |
| `slow_parameter_passing` | Slow Parameter Passing | Quickfix | IRule |  |  |
| `unsecure_fae` | Unsecure FAE | Experimental | IRule |  |  |

## Security (4)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `dangerous_statement` | Dangerous statement | SingleFile | ABAPRule |  |  |
| `forbidden_kernel_write` | Forbidden kernel WRITE | SingleFile | ABAPRule |  |  |
| `modify_only_own_db_tables` | Modify only own DB tables |  | IRule |  |  |
| `no_dynamic_stuff` | No dynamic stuff | SingleFile | ABAPRule |  |  |

## Upport (2)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `cds_legacy_view` | CDS Legacy View | SingleFile | IRule |  |  |
| `strict_sql` | Strict SQL | Quickfix | ABAPRule |  |  |

## Downport (2)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `downport` | Downport statement | Quickfix | IRule |  |  |
| `downport_unavailable` | Downport unavailable |  | IRule |  |  |

## Ohne Kategorie (120)

| Regel | Titel | Tags | Art | Clean | MVP |
|---|---|---|---|---|---|
| `7bit_ascii` | Check for 7bit ascii | SingleFile | IRule |  |  |
| `abapdoc_empty` | Empty ABAP Doc | SingleFile | ABAPRule |  |  |
| `abapdoc_html_tag` | Unsupported HTML tag in ABAP Doc | SingleFile | ABAPRule |  |  |
| `abapdoc_leading_at` | ABAP Doc line starting with @ | SingleFile | ABAPRule |  |  |
| `abapdoc_parameter_names` | ABAP Doc parameter names | SingleFile | ABAPRule |  |  |
| `abapdoc_short_link` | Use short form of ABAP Doc links | SingleFile, Quickfix | ABAPRule |  |  |
| `abapdoc_shorttext_length` | ABAP Doc shorttext too long | SingleFile | ABAPRule |  |  |
| `add_test_attributes` | Add test attributes for tests classes with test methods | SingleFile | ABAPRule |  |  |
| `alias_never_reassigned` | Alias never reassigned | Quickfix | IRule |  |  |
| `allowed_object_types` | Check allowed object types | SingleFile | IRule |  |  |
| `ambiguous_statement` | Check for ambigious statements | SingleFile | ABAPRule | ✓ |  |
| `begin_single_include` | BEGIN contains single INCLUDE | SingleFile | ABAPRule |  |  |
| `boolean_flag_via_if` | Boolean flag via IF | Quickfix | IRule |  |  |
| `bound_check_after_create` | Bound check after create | Quickfix | IRule |  |  |
| `cast_via_generic_reference` | Cast via generic reference | Quickfix | IRule |  |  |
| `catch_and_raise` | Catch and re-raise same exception | SingleFile | ABAPRule |  |  |
| `cds_comment_style` | CDS Comment Style | SingleFile | IRule |  |  |
| `cds_field_order` | CDS Field Order | SingleFile | IRule |  |  |
| `chain_mainly_declarations` | Chain mainly declarations | SingleFile, Quickfix | ABAPRule |  |  |
| `changing_sorted_line` | Line of a sorted or hashed table passed to CHANGING | SingleFile | IRule |  |  |
| `character_field_literal_blanks` | Ignored blanks in character field literals | SingleFile, Quickfix | ABAPRule |  |  |
| `check_abstract` | Check abstract methods and classes | SingleFile | ABAPRule |  |  |
| `check_subrc` | Check sy-subrc | SingleFile, Quickfix | ABAPRule |  |  |
| `check_text_elements` | Check text elements |  | IRule |  |  |
| `classic_exceptions_overlap` | Classic exceptions overlap when catching | SingleFile | ABAPRule |  |  |
| `clear_after_declaration` | CLEAR after declaration | Quickfix | IRule |  |  |
| `clear_before_overwrite` | CLEAR before overwrite | Quickfix | IRule |  |  |
| `constant_condition` | Constant condition | Quickfix | IRule |  |  |
| `copy_chain` | Copy chain | Quickfix | IRule |  |  |
| `copy_of_initial_variable` | Copy of initial variable | Quickfix | IRule |  |  |
| `cyclic_oo` | Cyclic OO |  | IRule |  |  |
| `cyclomatic_complexity` | Cyclomatic Complexity | SingleFile | IRule |  |  |
| `definitions_in_module` | Definitions inside MODULE | SingleFile | ABAPRule |  |  |
| `definitions_top` | Place definitions in top of routine | SingleFile, Quickfix | ABAPRule |  |  |
| `delete_index_in_loop` | DELETE INDEX sy-tabix inside a LOOP over the same table | SingleFile | ABAPRule |  |  |
| `description_empty` | Description in class must exist |  | IRule | ✓ |  |
| `dynamic_where_empty` | Dynamic WHERE can be empty | SingleFile | ABAPRule |  |  |
| `empty_event` | Empty selection screen or list processing event block | SingleFile | ABAPRule |  |  |
| `empty_statement` | Remove empty statement | Quickfix, SingleFile | ABAPRule | ✓ |  |
| `field_symbol_never_assigned` | Field symbol never assigned | SingleFile | ABAPRule |  |  |
| `fm_global_parameters_obsolete` | FM Global Parameters Obsolete |  | IRule |  |  |
| `forbidden_addition` | Forbidden Addition | SingleFile | ABAPRule |  |  |
| `forbidden_identifier` | Forbidden Identifier | SingleFile | ABAPRule |  |  |
| `forbidden_pseudo_and_pragma` | Forbidden pseudo comments and pragma | Quickfix, SingleFile | ABAPRule |  |  |
| `forbidden_statement` | Forbidden Statement | SingleFile | ABAPRule |  |  |
| `forbidden_types` | Forbidden Types |  | IRule |  |  |
| `forbidden_void_type` | Forbidden Void Types |  | IRule |  |  |
| `form_tables_obsolete` | TABLES parameters are obsolete | SingleFile | ABAPRule | ✓ |  |
| `fully_type_constants` | Fully type constants | SingleFile | ABAPRule |  |  |
| `fully_type_itabs` | Fully type internal tables | SingleFile | ABAPRule |  |  |
| `function_module_recommendations` | Function Module Recommendations | SingleFile | ABAPRule |  |  |
| `generic_regex` | Generic regex | SingleFile | IRule |  |  |
| `identical_conditions` | Identical conditions | SingleFile | ABAPRule |  |  |
| `identical_contents` | Identical contents | SingleFile | ABAPRule |  |  |
| `identical_descriptions` | Identical descriptions |  | IRule |  |  |
| `identical_move` | Identical move | SingleFile | ABAPRule |  |  |
| `implicit_start_of_selection` | Implicit START-OF-SELECTION | SingleFile | ABAPRule |  |  |
| `importing_reference_escapes` | Reference to an IMPORTING parameter leaves the method |  | IRule |  |  |
| `inline_generic_source` | Fixed type chosen for a generic type | Quickfix | IRule |  |  |
| `inline_packed_computation` | Inline declaration from a packed computation |  | IRule |  |  |
| `intf_referencing_clas` | INTF referencing CLAS |  | IRule |  |  |
| `invalid_table_index` | Invalid Table Index | SingleFile, Quickfix | ABAPRule |  |  |
| `is_assigned_in_loop` | IS ASSIGNED after READ TABLE or ASSIGN in a loop | SingleFile, Quickfix | ABAPRule |  |  |
| `loop_target_misuse` | LOOP and READ TABLE targets used wrongly | SingleFile | ABAPRule |  |  |
| `many_parentheses` | Too many parentheses | SingleFile, Quickfix | ABAPRule |  |  |
| `modify_key_only_table` | MODIFY on a table with key fields only |  | IRule |  |  |
| `msag_consistency` | MSAG consistency check |  | IRule | ✓ |  |
| `no_aliases` | No ALIASES | SingleFile | ABAPRule |  |  |
| `no_exclamation_escape` | No exclamation escape | SingleFile, Quickfix | ABAPRule |  |  |
| `no_external_form_calls` | No external FORM calls | SingleFile | ABAPRule |  |  |
| `no_macros` | No macros | SingleFile | ABAPRule |  |  |
| `no_yoda_conditions` | No Yoda conditions | SingleFile | ABAPRule |  |  |
| `nrob_consistency` | Number range consistency | SingleFile | IRule |  |  |
| `omit_preceding_zeros` | Omit preceding zeros | SingleFile, Quickfix | ABAPRule |  |  |
| `pragma_style` | Pragma Style | SingleFile | ABAPRule |  |  |
| `prefer_raise_message` | Prefer RAISE EXCEPTION with MESSAGE | SingleFile | ABAPRule |  |  |
| `preferred_compare_operator` | Preferred compare operator | SingleFile, Quickfix | ABAPRule | ✓ | ✓ |
| `preferred_parameter_ignored` | PREFERRED PARAMETER is ignored | SingleFile, Quickfix | ABAPRule |  |  |
| `reduce_string_templates` | Reduce string templates | SingleFile | ABAPRule |  |  |
| `redundant_cast` | Redundant Cast | Quickfix | IRule |  |  |
| `redundant_conversion` | Redundant Conversion | Quickfix | IRule |  |  |
| `release_idoc` | Release iDoc |  | IRule |  |  |
| `remove_descriptions` | Remove descriptions |  | IRule |  |  |
| `rfc_error_handling` | RFC error handling | SingleFile | ABAPRule | ✓ |  |
| `select_add_order_by` | SELECT add ORDER BY | SingleFile | IRule |  |  |
| `select_single_full_key` | Detect SELECT SINGLE which are possibily not unique | Quickfix | IRule |  |  |
| `selection_screen_texts_missing` | Selection screen texts missing |  | IRule |  |  |
| `short_case` | Short CASE | SingleFile | ABAPRule | ✓ |  |
| `sicf_consistency` | SICF consistency |  | IRule |  |  |
| `single_use_expression_temp` | Single use expression temporary | Quickfix | IRule |  |  |
| `smim_consistency` | SMIM consistency check |  | IRule |  |  |
| `sort_empty_key` | Statement uses the empty primary key of a table | SingleFile, Quickfix | IRule |  |  |
| `sort_required` | BINARY SEARCH or DELETE ADJACENT DUPLICATES without a matching SORT | SingleFile | IRule |  |  |
| `sql_value_conversion` | Implicit SQL Value Conversion |  | IRule |  |  |
| `stale_subrc` | sy-subrc checked after a method call | SingleFile | ABAPRule |  |  |
| `subrc_after_assign` | sy-subrc checked after ASSIGN | SingleFile, Quickfix | ABAPRule |  |  |
| `superfluous_value` | Superfluous VALUE | SingleFile | ABAPRule |  |  |
| `suspicious_loop` | Suspicious loop |  | IRule |  |  |
| `sy_modification` | Modification of SY fields | SingleFile | ABAPRule |  |  |
| `sy_read_restriction` | SY field read restriction | SingleFile | ABAPRule |  |  |
| `sy_tabix_after_read` | sy-tabix read after READ TABLE without a sy-subrc check | SingleFile | ABAPRule |  |  |
| `tabl_enhancement_category` | TABL enhancement category must be set |  | IRule | ✓ |  |
| `tables_declared_locally` | Check for locally declared TABLES | SingleFile | ABAPRule |  |  |
| `try_cast_empty_catch` | TRY around cast with empty CATCH | Quickfix | IRule |  |  |
| `try_without_catch` | TRY without CATCH | SingleFile | ABAPRule |  |  |
| `type_form_parameters` | Type FORM parameters | SingleFile | ABAPRule |  |  |
| `unit_test_assertions` | Unit test assertions |  | ABAPRule |  |  |
| `unnecessary_chaining` | Unnecessary Chaining | SingleFile, Quickfix | ABAPRule |  |  |
| `unnecessary_continue` | Unnecessary CONTINUE | SingleFile, Quickfix | ABAPRule |  |  |
| `unnecessary_copy` | Unnecessary copy | Quickfix | IRule |  |  |
| `unnecessary_pragma` | Unnecessary Pragma | SingleFile | ABAPRule |  |  |
| `unnecessary_return` | Unnecessary Return | SingleFile, Quickfix | ABAPRule |  |  |
| `unreachable_code` | Unreachable code | SingleFile | ABAPRule | ✓ | ✓ |
| `unused_ddic` | Unused DDIC |  | IRule |  |  |
| `unused_macros` | Unused macros | Quickfix | IRule |  |  |
| `unused_methods` | Unused methods | Quickfix | IRule |  |  |
| `unused_types` | Unused types | Quickfix | IRule |  |  |
| `unused_variables` | Unused variables | Quickfix | IRule |  |  |
| `when_others_last` | WHEN OTHERS last | SingleFile | ABAPRule | ✓ |  |
| `wrong_abapdoc_position` | Wrong ABAP Doc position | SingleFile, Quickfix | ABAPRule |  |  |
