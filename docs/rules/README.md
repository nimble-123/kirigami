# Regeln

Die Regeln von kirigami, eine Datei je Regel unter [`crates/kirigami_rules/src/rules/`](../../crates/kirigami_rules/src/rules/). `kirigami rules` listet sie mit Gruppe, Schweregrad und Profilen, `kirigami rules <id>` zeigt Beschreibung, Beispiele, Optionen und Standardkonfiguration. Vorlage ist abaplint ([Regelkatalog](abaplint-catalog.md)); IDs, Optionen und Meldungen folgen abaplint, Optionen in `snake_case` (`maxIssuesPerFile` → `max_issues_per_file`, `exitFromSQL` → `exit_from_sql`). Meldungstexte gehören zur Kompatibilität: Werkzeuge, die Befunde über Datei, Regel und Meldung wiedererkennen, sollen nach dem Umstieg dieselben Schlüssel finden; Abweichungen stehen unten.

abaplints `check_syntax` (volle Syntax- und Typprüfung: unbekannte Variablen, Typen, Methoden) hat kirigami nicht, siehe [ADR-0004](../adr/0004-kein-check-syntax.md); `kirigami import` warnt, wenn eine `abaplint.json` sie einschaltet.

| Regel | Gruppe | Standard | recommended | clean | Fix |
|---|---|---|---|---|---|
| `7bit_ascii` | Other | warning |  |  |  |
| `abapdoc` | Styleguide | warning |  |  |  |
| `abapdoc_empty` | Other | warning |  |  |  |
| `abapdoc_html_tag` | Other | warning |  |  |  |
| `abapdoc_leading_at` | Other | warning |  |  |  |
| `abapdoc_parameter_names` | Other | warning |  |  |  |
| `abapdoc_short_link` | Other | warning |  |  | ✓ |
| `abapdoc_shorttext_length` | Other | warning |  |  |  |
| `add_test_attributes` | Other | warning |  |  |  |
| `aff_and_xml` | Syntax | error | ✓ |  |  |
| `alias_never_reassigned` | Other | error |  |  | ✓ |
| `align_parameters` | Styleguide | warning |  |  | ✓ |
| `align_pseudo_comments` | Whitespace | warning |  |  | ✓ |
| `align_type_expressions` | Whitespace | warning |  |  | ✓ |
| `allowed_object_naming` | Syntax | error | ✓ |  |  |
| `allowed_object_types` | Other | warning |  |  |  |
| `ambiguous_statement` | Sonstige | warning | ✓ | ✓ |  |
| `avoid_use` | Styleguide | warning |  | ✓ | ✓ |
| `bdef_check_syntax` | Syntax | error | ✓ |  |  |
| `bdef_parser_error` | Syntax | error | ✓ |  |  |
| `begin_end_names` | Syntax | error | ✓ | ✓ | ✓ |
| `begin_single_include` | Other | warning |  |  |  |
| `boolean_flag_via_if` | Other | error |  |  | ✓ |
| `bound_check_after_create` | Other | error |  |  | ✓ |
| `call_transaction_authority_check` | Styleguide | warning |  |  |  |
| `cast_via_generic_reference` | Other | error |  |  | ✓ |
| `catch_and_raise` | Other | warning |  |  |  |
| `cds_association_name` | Naming | warning |  |  |  |
| `cds_check_syntax` | Syntax | error |  |  |  |
| `cds_comment_style` | Other | warning |  |  |  |
| `cds_field_order` | Other | warning |  |  |  |
| `cds_legacy_view` | Upport | warning |  |  |  |
| `cds_naming` | Naming | warning |  |  |  |
| `cds_parser_error` | Syntax | error | ✓ |  |  |
| `chain_mainly_declarations` | Other | warning |  |  | ✓ |
| `change_if_to_case` | Styleguide | warning |  |  |  |
| `changing_sorted_line` | Other | error |  |  |  |
| `character_field_literal_blanks` | Other | warning |  |  | ✓ |
| `check_abstract` | Other | warning |  |  |  |
| `check_comments` | Styleguide | warning |  |  |  |
| `check_ddic` | Syntax | error |  |  |  |
| `check_include` | Syntax | error | ✓ |  |  |
| `check_subrc` | Other | warning |  |  | ✓ |
| `check_text_elements` | Other | warning |  |  |  |
| `check_transformation_exists` | Syntax | error | ✓ | ✓ |  |
| `class_attribute_names` | Naming | warning |  |  |  |
| `classic_exceptions_overlap` | Other | warning |  |  |  |
| `clear_after_declaration` | Other | warning |  |  | ✓ |
| `clear_before_overwrite` | Other | error |  |  | ✓ |
| `clear_exporting_parameters` | Styleguide | error |  |  |  |
| `cloud_types` | Syntax | error | ✓ |  |  |
| `colon_missing_space` | Whitespace | warning |  |  | ✓ |
| `commented_code` | Styleguide | warning |  | ✓ | ✓ |
| `constant_classes` | Styleguide | warning |  |  |  |
| `constant_condition` | Other | warning |  |  | ✓ |
| `constructor_visibility_public` | Styleguide | warning |  | ✓ |  |
| `contains_tab` | Styleguide | warning |  |  | ✓ |
| `copy_chain` | Other | warning |  |  | ✓ |
| `copy_of_initial_variable` | Other | warning |  |  | ✓ |
| `cyclic_oo` | Other | error |  |  |  |
| `cyclomatic_complexity` | Other | warning |  |  |  |
| `dangerous_statement` | Security | warning |  |  |  |
| `db_operation_in_loop` | Performance | warning |  |  |  |
| `definitions_in_module` | Other | warning |  |  |  |
| `definitions_top` | Other | warning |  |  | ✓ |
| `delete_index_in_loop` | Other | warning |  |  |  |
| `description_empty` | Sonstige | warning |  | ✓ |  |
| `double_space` | Whitespace | warning |  |  | ✓ |
| `dynamic_where_empty` | Other | warning |  |  |  |
| `dynpro_checks` | Syntax | error | ✓ |  |  |
| `easy_to_find_messages` | Other | error |  |  |  |
| `else_after_all_returns` | Styleguide | warning |  |  | ✓ |
| `empty_event` | Other | warning |  |  |  |
| `empty_line_in_statement` | Styleguide | warning |  | ✓ | ✓ |
| `empty_statement` | Sonstige | warning | ✓ | ✓ | ✓ |
| `empty_structure` | Styleguide | warning |  | ✓ |  |
| `exit_or_check` | Styleguide | warning |  |  | ✓ |
| `expand_macros` | Styleguide | warning |  |  |  |
| `exporting` | Styleguide | warning |  | ✓ | ✓ |
| `field_symbol_never_assigned` | Other | warning |  |  |  |
| `final_newline` | Whitespace | warning |  |  | ✓ |
| `fm_global_parameters_obsolete` | Other | warning |  |  |  |
| `forbidden_addition` | Other | warning |  |  |  |
| `forbidden_identifier` | Other | warning |  |  |  |
| `forbidden_kernel_write` | Security | warning |  |  |  |
| `forbidden_pseudo_and_pragma` | Other | warning |  |  | ✓ |
| `forbidden_statement` | Other | warning |  |  |  |
| `forbidden_types` | Other | error |  |  |  |
| `forbidden_void_type` | Other | error |  |  |  |
| `form_tables_obsolete` | Sonstige | warning |  | ✓ |  |
| `fully_type_constants` | Other | warning |  |  |  |
| `fully_type_itabs` | Other | warning |  |  |  |
| `function_module_parameter_names` | Naming | warning |  |  |  |
| `function_module_recommendations` | Other | warning |  |  |  |
| `function_parameter_type` | Syntax | error |  |  |  |
| `functional_writing` | Styleguide | warning |  | ✓ | ✓ |
| `generic_regex` | Other | warning |  |  |  |
| `global_class` | Syntax | error | ✓ | ✓ |  |
| `identical_conditions` | Other | warning |  |  |  |
| `identical_contents` | Other | warning |  |  |  |
| `identical_descriptions` | Other | warning |  |  |  |
| `identical_form_names` | Syntax | error | ✓ | ✓ |  |
| `identical_move` | Other | warning |  |  |  |
| `if_in_if` | Styleguide | warning |  | ✓ | ✓ |
| `implement_methods` | Syntax | error | ✓ | ✓ | ✓ |
| `implicit_start_of_selection` | Other | warning |  |  |  |
| `importing_reference_escapes` | Other | error |  |  |  |
| `in_statement_indentation` | Whitespace | warning |  |  | ✓ |
| `indentation` | Whitespace | warning |  | ✓ | ✓ |
| `index_completely_contained` | Performance | warning |  |  |  |
| `inline_data_old_versions` | Syntax | error |  | ✓ |  |
| `inline_generic_source` | Other | error |  |  | ✓ |
| `inline_packed_computation` | Other | error |  |  |  |
| `intf_referencing_clas` | Other | error |  |  |  |
| `invalid_date_literal` | Syntax | error |  |  |  |
| `invalid_table_index` | Other | warning |  |  | ✓ |
| `is_assigned_in_loop` | Other | warning |  |  | ✓ |
| `keep_single_parameter_on_one_line` | Styleguide | warning |  |  | ✓ |
| `keyword_case` | Styleguide | warning |  |  | ✓ |
| `line_break_multiple_parameters` | Styleguide | warning |  |  | ✓ |
| `line_break_style` | Whitespace | warning |  |  |  |
| `line_length` | Styleguide | warning | ✓ | ✓ |  |
| `line_only_punc` | Styleguide | warning |  |  | ✓ |
| `literal_exceeds_target` | Syntax | error |  |  |  |
| `local_class_naming` | Naming | warning |  |  |  |
| `local_testclass_consistency` | Syntax | error | ✓ |  |  |
| `local_variable_names` | Naming | warning |  |  |  |
| `loop_target_misuse` | Other | warning |  |  |  |
| `macro_naming` | Naming | warning |  |  |  |
| `main_file_contents` | Syntax | error | ✓ | ✓ |  |
| `many_parentheses` | Other | warning |  |  | ✓ |
| `max_one_method_parameter_per_line` | Whitespace | warning |  |  | ✓ |
| `max_one_statement` | Styleguide | warning |  | ✓ | ✓ |
| `message_exists` | Syntax | error | ✓ | ✓ |  |
| `method_implemented_twice` | Syntax | error | ✓ |  |  |
| `method_length` | Styleguide | warning |  | ✓ |  |
| `method_overwrites_builtin` | Naming | warning |  |  |  |
| `method_parameter_names` | Naming | warning |  |  |  |
| `mix_returning` | Syntax | warning |  | ✓ |  |
| `modify_key_only_table` | Other | error |  |  |  |
| `modify_only_own_db_tables` | Other | error |  |  |  |
| `msag_consistency` | Sonstige | error | ✓ | ✓ |  |
| `names_no_dash` | Naming | warning |  |  |  |
| `nesting` | Styleguide | warning |  | ✓ |  |
| `newline_between_methods` | Whitespace | warning |  |  | ✓ |
| `no_aliases` | Other | warning |  |  |  |
| `no_chained_assignment` | Styleguide | warning |  |  | ✓ |
| `no_comments_between_methods` | Syntax | error | ✓ |  |  |
| `no_dynamic_stuff` | Security | error |  |  |  |
| `no_exclamation_escape` | Other | warning |  |  | ✓ |
| `no_external_form_calls` | Other | warning |  |  |  |
| `no_inline_in_optional_branches` | Styleguide | warning |  |  |  |
| `no_macros` | Other | warning |  |  |  |
| `no_mandt_in_database_operations` | Syntax | error |  |  |  |
| `no_prefixes` | Styleguide | warning |  |  |  |
| `no_public_attributes` | Styleguide | warning |  |  |  |
| `no_yoda_conditions` | Other | warning |  |  |  |
| `nrob_consistency` | Other | warning |  |  |  |
| `object_naming` | Naming | warning |  |  |  |
| `obsolete_statement` | Styleguide | warning | ✓ | ✓ | ✓ |
| `omit_parameter_name` | Styleguide | error |  |  | ✓ |
| `omit_preceding_zeros` | Other | warning |  |  | ✓ |
| `omit_receiving` | Styleguide | warning |  |  | ✓ |
| `parser_bad_exceptions` | Syntax | error | ✓ |  |  |
| `parser_error` | Syntax | error | ✓ | ✓ |  |
| `parser_missing_space` | Syntax | error | ✓ |  |  |
| `pragma_style` | Other | warning |  |  | ✓ |
| `prefer_abap_bool` | Styleguide | warning |  |  | ✓ |
| `prefer_abap_bool_values` | Styleguide | warning |  |  | ✓ |
| `prefer_corresponding` | Styleguide | warning |  |  |  |
| `prefer_inline` | Styleguide | warning |  |  | ✓ |
| `prefer_inline_cast` | Styleguide | warning |  |  | ✓ |
| `prefer_insert_into_table` | Styleguide | warning |  |  | ✓ |
| `prefer_is_not` | Styleguide | warning |  |  | ✓ |
| `prefer_pragmas` | Styleguide | warning |  |  |  |
| `prefer_raise_exception_new` | Styleguide | warning |  |  | ✓ |
| `prefer_raise_message` | Other | warning |  |  |  |
| `prefer_returning_to_exporting` | Styleguide | warning |  |  |  |
| `prefer_string_template` | Styleguide | warning |  |  | ✓ |
| `prefer_xsdbool` | Styleguide | warning |  |  | ✓ |
| `preferred_compare_operator` | Sonstige | warning |  | ✓ | ✓ |
| `preferred_parameter_ignored` | Other | warning |  |  | ✓ |
| `prefix_is_current_class` | Styleguide | warning |  |  | ✓ |
| `range_row_values` | Syntax | error |  |  |  |
| `reduce_procedural_code` | Styleguide | warning |  |  |  |
| `reduce_string_templates` | Other | warning |  |  |  |
| `redundant_cast` | Other | error |  |  | ✓ |
| `redundant_conversion` | Other | error |  |  | ✓ |
| `release_idoc` | Other | warning |  |  |  |
| `remove_descriptions` | Other | warning |  |  |  |
| `rfc_error_handling` | Sonstige | warning | ✓ | ✓ |  |
| `select_add_order_by` | Other | error |  |  |  |
| `select_performance` | Performance | error |  |  |  |
| `select_single_full_key` | Other | error |  |  | ✓ |
| `selection_screen_naming` | Naming | warning |  |  |  |
| `selection_screen_texts_missing` | Other | warning |  |  |  |
| `sequential_blank` | Whitespace | warning | ✓ | ✓ | ✓ |
| `sequential_read_sorted` | Performance | warning |  |  |  |
| `short_case` | Sonstige | warning |  | ✓ |  |
| `sicf_consistency` | Other | warning |  |  |  |
| `single_use_expression_temp` | Other | warning |  |  | ✓ |
| `slow_parameter_passing` | Performance | error |  |  | ✓ |
| `smim_consistency` | Other | warning |  |  |  |
| `sort_empty_key` | Other | error |  |  | ✓ |
| `sort_required` | Other | warning |  |  |  |
| `space_before_colon` | Whitespace | warning |  |  | ✓ |
| `space_before_dot` | Styleguide | warning |  |  | ✓ |
| `sql_escape_host_variables` | Syntax | error |  |  | ✓ |
| `sql_value_conversion` | Other | warning |  |  |  |
| `stale_subrc` | Other | warning |  |  |  |
| `start_at_tab` | Styleguide | warning |  |  |  |
| `static_call_via_instance` | Styleguide | error |  |  |  |
| `strict_sql` | Upport | warning |  |  | ✓ |
| `subrc_after_assign` | Other | warning |  |  | ✓ |
| `superclass_final` | Syntax | error | ✓ | ✓ |  |
| `superfluous_value` | Other | warning |  |  |  |
| `suspicious_loop` | Other | warning |  |  |  |
| `sy_modification` | Other | warning |  |  |  |
| `sy_read_restriction` | Other | warning |  |  |  |
| `sy_tabix_after_read` | Other | warning |  |  |  |
| `tabl_enhancement_category` | Sonstige | warning |  | ✓ |  |
| `tables_declared_locally` | Other | warning |  |  |  |
| `try_cast_empty_catch` | Other | warning |  |  | ✓ |
| `try_without_catch` | Other | warning |  |  |  |
| `type_form_parameters` | Other | warning |  |  |  |
| `types_naming` | Naming | warning |  |  |  |
| `uncaught_exception` | Syntax | error |  |  |  |
| `unhandled_classic_exception` | Other | warning |  |  |  |
| `unit_test_assertions` | Other | warning |  |  |  |
| `unknown_types` | Syntax | error |  |  |  |
| `unnecessary_chaining` | Other | warning |  |  | ✓ |
| `unnecessary_continue` | Other | warning |  |  | ✓ |
| `unnecessary_copy` | Other | error |  |  | ✓ |
| `unnecessary_loop_guard` | Styleguide | warning |  |  | ✓ |
| `unnecessary_pragma` | Other | warning |  |  | ✓ |
| `unnecessary_return` | Other | warning |  |  | ✓ |
| `unreachable_code` | Sonstige | error | ✓ | ✓ |  |
| `unsecure_fae` | Performance | warning |  |  |  |
| `unused_ddic` | Other | warning |  |  |  |
| `unused_macros` | Other | warning |  |  | ✓ |
| `unused_methods` | Other | warning |  |  | ✓ |
| `unused_types` | Other | warning |  |  | ✓ |
| `unused_variables` | Other | warning |  |  | ✓ |
| `use_bool_expression` | Styleguide | warning |  |  | ✓ |
| `use_class_based_exceptions` | Styleguide | warning |  |  |  |
| `use_line_exists` | Styleguide | warning |  |  |  |
| `use_message_class` | Styleguide | error |  |  |  |
| `use_new` | Styleguide | warning |  | ✓ | ✓ |
| `when_others_last` | Sonstige | warning |  | ✓ |  |
| `whitespace_end` | Whitespace | warning |  |  | ✓ |
| `wrong_abapdoc_position` | Other | warning |  |  | ✓ |
| `xml_bom` | Syntax | error |  |  |  |
| `xml_consistency` | Syntax | error | ✓ |  |  |
| `xml_indentation` | Whitespace | warning |  |  | ✓ |

Den Schweregrad setzt abaplint für jede Regel auf `error`; kirigami unterscheidet Syntaxregeln (`error`) von Stilregeln (`warning`). Der Inhalt der Befunde ist davon nicht berührt.

## Abweichungen von abaplint

Der Paritätstest (`cargo xtask parity`, DESIGN Kap. 11) vergleicht kirigami mit der gepinnten abaplint-Version über den öffentlichen Korpus; jede Abweichung dort steht mit Begründung in [`corpus/parity-exceptions.toml`](../../corpus/parity-exceptions.toml), offene Funde kommen als Issues mit Label `parity` dazu. Die bewussten Abweichungen je Regel:

| Regel | Abweichung | Grund |
|---|---|---|
| `parser_error` | Meldung und Bereich kommen vom kirigami-Parser (`DATA statement: incomplete statement` an der Stelle des Fehlers, `missing ENDIF` am Block) statt `Statement does not exist …` über die ganze Anweisung. Nicht lesbare Dateien (kein UTF-8) sind ein Befund. | Genauere Meldungen; die Datei und Anweisung stimmen überein. |
| `cds_parser_error` | Prüft auch Access Controls (DCL) und Service-Definitionen (SRVD); die Meldung nennt den ersten Fehler mit Zeile und Spalte. | abaplint hat für DCL und SRVD keinen Parser; kirigami schon (FR-04). |
| `begin_end_names` | Dateien mit irgendeinem Syntaxfehler werden übersprungen. | Entspricht abaplint, das bei unbekannten Anweisungen oder fehlender Struktur abbricht. |
| `obsolete_statement` | Keine Fixes in Kettensätzen; `cl_abap_regex`, `cl_abap_matcher` und `FIND … REGEX` werden ohne Rücksicht auf Groß- und Kleinschreibung erkannt. | Der Fix ersetzt die ganze Anweisung und würde den Kettensatz zerstören; ABAP unterscheidet bei Namen keine Groß- und Kleinschreibung. |
| `sequential_blank` | Der Fix löscht genau die überzähligen Leerzeilen. | Gleiches Ergebnis wie abaplint, auch am Dateiende. |
| `implement_methods` | Eine Oberklasse, die weder im Projekt noch in den Abhängigkeiten liegt, gilt als vollständig; Interfaces ohne Quelle werden übersprungen. Fehlende Methoden lokaler Klassen werden in der Datei der Implementierung gemeldet (bei globalen Klassen also in `locals_imp`). Der Fix fügt einen Methoden-Rumpf mit `RETURN.` ein. | Ohne SAP-Standardobjekte (tolerant per Default) wären Treffer gegen `cl_*`/`if_*` Fehlalarme; abaplint meldet ohne Abhängigkeit einen Syntaxfehler. |
| `method_length` | Der SQLScript-Rumpf einer AMDP-Methode zählt nicht als ABAP-Anweisungen, macht die Methode aber auch nicht leer. | abaplint zerlegt SQLScript wie ABAP. |
| alle Regeln | Regeln des Layouts (Whitespace, `line_length`, `keyword_case`, `align_parameters`, …) prüfen keine Makroexpansionen; abaplint misst dort Positionen, die alle auf dem Aufruf liegen. Text, den abaplint aus Tokens einer Expansion zusammensetzt, trennt es überall mit Leerzeichen (`sy - subrc`), sodass etwa `check_subrc` eine Prüfung von `sy-subrc` im Makro übersieht; kirigami liest die Expansion, wie sie lautet. Makros aus `syntax.globalMacros` werden nicht expandiert; Makros aus Includes desselben Programms gelten für alle Dateien des Programms, auch vor dem `INCLUDE`. Generierte Objekte (`[skip_generated]`) werden standardmäßig übersprungen, bei abaplint nur, wenn `global.skipGenerated…` gesetzt ist. | Befunde, die nur aus den Positionen der Expansion folgen, sind Fehlalarme. Befunde in generiertem Code lassen sich nicht beheben. |
| `unreachable_code` | `RAISE RESUMABLE EXCEPTION` beendet den Block nicht. | Nach der Behandlung kann die Ausführung hinter der Anweisung weitergehen; abaplint hat das als offenen Punkt. |
| `superclass_final` | Eine Oberklasse, die weder im Objekt noch als globale Klasse im Projekt oder in den Abhängigkeiten liegt, wird nicht gemeldet. | abaplint meldet ohne SAP-Standardobjekte `cx_static_check` und ähnliche als „not found“; kirigami ist bei unbekannten Objekten tolerant. |
| `description_empty` | Ohne XML-Datei wird auf der Hauptdatei der Klasse gemeldet. | abaplint meldet auf der ersten Datei des Objekts, deren Reihenfolge vom Dateisystem abhängt. |
| `message_exists` | Jede statische Angabe von Nachrichtenklasse und -nummer wird geprüft, auch in Includes und hinter Stellen, die abaplints Typprüfung nicht versteht. | abaplint sammelt die Verweise in seiner Syntaxprüfung und hört beim ersten Fehler auf (ohne SAP-Abhängigkeiten oft früh); kirigami braucht dafür keine Typanalyse. |
| `commented_code` | Zeilen aus Prosa, die abaplints Parser zufällig als Anweisung liest (oder umgekehrt), können abweichen; die Zerlegung in Anweisungen folgt sonst abaplint. | Beide Werkzeuge raten, ob ein Kommentar Code ist; die Grenzfälle stehen in `corpus/parity-exceptions.toml`. |
| `avoid_use` | Die Optionen `execSQL`, `kernelCall`, `communication` und `endselect` aus älteren abaplint-Versionen gibt es nicht. | Die gepinnte abaplint-Version kennt sie ebenfalls nicht mehr; `kirigami import` meldet sie. |
| `xml_bom` | Kein Fix. | Die Fixes von kirigami arbeiten auf dem normalisierten Text ohne BOM. |
| `dynpro_checks` | Die Meldung zu einer Bildschirmdatei ohne Dynpro nennt den Pfad, wie kirigami ihn ausgibt. | abaplint nennt den absoluten Pfad, der vom Rechner abhängt. |
| `bdef_check_syntax` | Eine Entität gilt als vorhanden, wenn eine Datendefinition des Laufs sie per Objektname, Entitätsname oder `@AbapCatalog.sqlViewName` definiert. | Wie abaplints DDIC-Suche, ohne Typanalyse. |
| `xml_consistency` | Die Meldung „XML parser error“ beschreibt den Fehler mit eigenen Worten (bei falschem End-Tag wie abaplint); die Optionen `*_severity` gelten nur, wenn gesetzt, sonst der Schweregrad der Regel. „Interface matching XML name not found“ prüft die Interfaces der Hauptdatei ohne Syntaxfehler. | abaplint nutzt den Validator von fast-xml-parser und setzt die Schweregrade fest auf `error`; die Interface-Definition kennt abaplint erst nach seiner Syntaxprüfung. |
| `contains_tab` | Der Fix ersetzt jeden Tabulator durch `spaces` Leerzeichen. | abaplints Quickfix ersetzt den ganzen Bereich vom ersten bis zum letzten Tabulator der Zeile, auch den Code dazwischen. |
| `no_chained_assignment`, `exit_or_check` | Die Fixes rücken die neuen Zeilen wie die Anweisung ein. | abaplint beginnt die Folgezeilen in Spalte 1. |
| `start_at_tab` | Der SQLScript-Rumpf einer AMDP-Methode wird nicht geprüft; Makrorümpfe schon, wie abaplint sie in Anweisungen zerlegt. | abaplint zerlegt auch AMDP-Rümpfe wie ABAP. |
| `use_line_exists` | Die vier Anweisungen, in denen `sy-tabix` gesucht wird, zählen Kommentare nicht mit. | abaplint zählt Kommentarzeilen als Anweisungen im Fenster mit; eine Datenflussanalyse hat keines der Werkzeuge. |
| `parser_702_chaining` | Nicht übernommen. | Die Regel prüft nur Release 7.02 und älter; kirigami unterstützt ab 7.50 (Non-Goal alte Releases). |
| `indentation` | Der Fix jedes Befunds rückt die ganze Datei ein, auch Zeilen jenseits der höchstens `max_issues_per_file` gemeldeten. | Sonst bräuchte `kirigami fix` bei vielen falsch eingerückten Zeilen mehrere Läufe (QS-7); abaplints Quickfix korrigiert nur die eine Zeile. |
| `else_after_all_returns` | Der Fix rückt den früheren ELSE-Zweig um eine Ebene aus, wenn das alte `ENDIF` allein in seiner Zeile steht. | abaplint lässt die Einrückung stehen; das Ergebnis soll ohne Formatter lesbar sein. |
| `prefer_string_template` | Der Fix entfernt schließende Leerzeichen aus `'…'`-Literalen und übernimmt Templates ohne eingebettete Ausdrücke direkt. | `&&` ignoriert schließende Leerzeichen von Textliteralen, ein Template behält sie; abaplints Fix ändert dort das Ergebnis. |
| `use_bool_expression` | Der Fix behält eine Inline-Deklaration `DATA( )` und fehlt, wenn im `IF` Kommentare stehen. | abaplints Fix lässt die Deklaration fallen (Syntaxfehler) und löscht Kommentare. |
| `line_break_multiple_parameters` | Der Fix ersetzt die Leerzeichen vor dem Parameter durch den Zeilenumbruch. | abaplint fügt den Umbruch nur ein und lässt Leerzeichen am Zeilenende stehen. |
| `expand_macros` | Kein Fix. | abaplints Fix ersetzt den Aufruf durch die Expansion, eine Zeile je Anweisung, ohne die Kommentare und die Einrückung des Rumpfs; kirigami bietet ihn nicht an. |
| `keyword_case` | Der Fix eines Befunds ändert alle Tokens der Anweisung und bei Kettensätzen auch die der Kettenteile, die abaplint nicht eigens meldet. | abaplint meldet je Anweisung bzw. Kettenkopf nur einen Befund; ohne Sammel-Fix bräuchte `kirigami fix` mehrere Läufe. |
| `align_parameters` | Der Fix richtet alle Parameter der Liste aus, nicht nur den gemeldeten. | abaplint meldet je Liste nur den ersten falsch ausgerichteten Parameter; ohne Sammel-Fix bräuchte `kirigami fix` mehrere Läufe. |
| `keep_single_parameter_on_one_line` | Kein Fix, wenn in der Parameterliste ein Kommentar steht. | abaplints Fix fügt die Liste zusammen und löscht den Kommentar. |
| `double_space` | Der Fix eines Befunds nach einem Schlüsselwort entfernt alle doppelten Leerzeichen nach Schlüsselwörtern der Anweisung. | abaplint meldet je Anweisung nur das erste; ohne Sammel-Fix bräuchte `kirigami fix` mehrere Läufe. |
| `in_statement_indentation` | Der Fix rückt alle zu wenig eingerückten Zeilen der Anweisung ein, nicht nur die gemeldete. | abaplint meldet je Anweisung nur die erste Zeile; ohne Sammel-Fix bräuchte `kirigami fix` mehrere Läufe. |
| `in_statement_indentation` | Anweisungen in Makrorümpfen werden nicht geprüft. | kirigami liest Makrorümpfe nicht als Anweisungen; abaplint prüft sie. |
| `downport_unavailable` | Nicht übernommen. | Die Regel meldet Anweisungen, die sich nicht nach 7.02 zurückportieren lassen; kirigami unterstützt ab 7.50 (Non-Goal alte Releases). |
| `strict_sql` | Der Fix nimmt das Leerzeichen vor dem verschobenen Teil mit. | abaplint lässt dort ein doppeltes Leerzeichen stehen. |
| `chain_mainly_declarations` | Der Fix schreibt jeden Teil der Kette als eigene Anweisung auf eine eigene Zeile, eingerückt wie die Kette. | abaplints Fix setzt die Teile hintereinander und lässt einen Fix je Kette nur für einen Teil zu. |
| `check_subrc` | Der Fix `##SUBRC_OK` gilt als prüfbedürftig und wird von `kirigami fix` nicht angewendet. | abaplint bietet ihn nur als alternativen Quickfix an; ein Pragma ersetzt keine Prüfung. |
| `forbidden_statement` | Die Namen sind die Anweisungsarten von kirigami; wo sie von abaplint abweichen, gelten auch abaplints Namen (`Move`, `Call`, `MethodDef`, `MethodImplementation` und andere). | Beide Werkzeuge teilen Schlüsselwörter unterschiedlich in Anweisungsarten auf. |
| `invalid_table_index` | Der Wert 0 einer Schlüsselkomponente (`itab[ col = 0 ]`) wird wie bei abaplint gemeldet, aber ohne Fix. | abaplints Fix ersetzt ihn durch 1 und liest damit eine andere Zeile. |
| `nrob_consistency` | Meldet einen Prozentsatz über 50 und eine fehlende Domäne im Fehler-Namensraum. | abaplint 2.120.146 verwirft seine Befunde (die Regel gibt eine leere Liste zurück). |
| `selection_screen_texts_missing` | Die Meldung nennt das Rahmenprogramm mit seinem abapGit-Dateinamen. | abaplint nennt den Pfad der Datei, der vom Arbeitsverzeichnis abhängt. |
| `check_text_elements` | Die Meldung nennt das Rahmenprogramm mit seinem abapGit-Dateinamen. | abaplint nennt den Pfad der Datei, der vom Arbeitsverzeichnis abhängt. |
| `sicf_consistency` | Prüft alle Handler-Klassen eines Dienstes. | abaplint liest bei mehreren Handlern keine Namen. |
| `forbidden_addition` | Ein unbekannter Anweisungsname oder eine leere Zusatzangabe treffen nichts. | abaplint bricht mit einem Konfigurationsfehler ab; kirigami meldet Konfigurationsfehler beim Laden, nicht je Regel. |
| `definitions_top` | Der Fix verschiebt alle späteren Definitionen der Routine auf einmal, eine Kette ganz, und schreibt bei `BEGIN OF … END OF` jede Anweisung auf eine eigene Zeile. | abaplint verschiebt je Lauf eine Definition und ersetzt jedes Komma des Textes, auch in Literalen; so braucht `fix` keine weiteren Läufe. |
| `unused_variables`, `unused_types` | Prüft auch Objekte, in denen abaplints Syntaxprüfung Fehler meldet, etwa weil SAP-Abhängigkeiten fehlen. | kirigami ist bei unbekannten SAP-Objekten tolerant; abaplint prüft Objekte mit Syntaxfehlern nicht. |
| `unused_variables`, `unused_types` | `ref->name` gilt ohne Typanalyse als Verwendung jedes gleichnamigen Attributs (bei lokalen Klassen nur im eigenen Objekt); `zcl_a=>name` und `zif_a~name` nur für die genannte Klasse, ihre Ober- und Unterklassen. | Ohne Typen lässt sich der Typ von `ref` nicht bestimmen; kirigami meldet im Zweifel nichts. |
| `unused_variables`, `unused_types` | Der Fix ist prüfbedürftig und wird von `kirigami fix` nicht angewendet. | Eine Variable kann dynamisch verwendet werden (`ASSIGN ('NAME')`), was keine statische Analyse sieht. |
| `prefer_inline_cast` | Dynamische Teile und unbekannte Anweisungen schließen die Datei aus, nicht das ganze Objekt; im Programmrumpf gilt der Helfer als einmal gelesen, wenn sein Name sonst nirgends in der Datei vorkommt. | kirigami prüft eine Datei für sich; Programmrumpf-Variablen haben keine Prozedur, deren Datenfluss kirigami verfolgt. |
| `cds_check_syntax` | Einfache Typen (`DRTY`) sind unbekannt; Felder werden bei `UNION` und bei Pfadausdrücken als Join-Quelle nicht geprüft. | kirigami liest `DRTY`-Dateien nicht; der CDS-Parser gliedert diese Teile nicht. |
| `no_dynamic_stuff` | Meldet auch dynamische Angaben in neuer Syntax, etwa `it[ 1 ]-('COL1')`, `USING KEY ('SK')` oder `WHERE (cond)` bei internen Tabellen. | abaplints Parser kennt diese Formen nicht und erkennt die Anweisungen nicht. |
