//! The ABAP grammar: named rules and one grammar per statement kind, in the
//! notation of [`super::dsl`].
//!
//! Statements are tried in table order among those that can start with the
//! statement's first word; statements that start with a name (assignments,
//! method calls) come last. A grammar must match the whole statement.

use crate::abap::SyntaxKind as K;

/// Named rules: name, node kind that wraps the match (if any), body.
pub(crate) const RULES: &[(&str, Option<K>, &str)] = &[
    // ---- common pieces -------------------------------------------------
    ("len", None, "^'(' ^<int> ^')'"),
    ("paren_id", None, "^'(' ^<id> ^')'"),
    ("meth_name", Some(K::Name), "<id> [^'~' ^<id>]"),
    ("ids", None, "<id>+"),
    (
        "friend",
        None,
        "!(PUBLIC | ABSTRACT | FINAL | CREATE | SHARED | FOR | INHERITING | RISK | DURATION \
         | GLOBAL | FRIENDS) <type>",
    ),
    ("text_ref", None, "<lit> | <operand>"),
    // ---- types ---------------------------------------------------------
    (
        "table_kind",
        None,
        "STANDARD | SORTED | HASHED | ANY | INDEX",
    ),
    (
        "key_comp",
        None,
        "!(WITH | INITIAL SIZE | VALUE IS | READ-ONLY | BOXED | OCCURS) (<dyn> | <id>)",
    ),
    (
        "table_key",
        Some(K::TableKey),
        "WITH [UNIQUE | NON-UNIQUE] (DEFAULT KEY | EMPTY KEY \
         | [SORTED | HASHED] KEY [<key_comp> [ALIAS <id>] COMPONENTS] <key_comp>* \
         | KEY <key_comp>* | HEADER LINE) \
         | INITIAL SIZE <expr> | WITH FURTHER SECONDARY KEYS | WITHOUT FURTHER SECONDARY KEYS",
    ),
    (
        "rap_type_word",
        None,
        "CREATE | UPDATE | DELETE | ACTION | IMPORT | RESULT | FUNCTION | READ | LINK | LOCK \
         | KEY | OF | FAILED | REPORTED | MAPPED | PERMISSIONS | REQUEST | FEATURES | INSTANCE \
         | GLOBAL | AUTHORIZATION | DETERMINATION | VALIDATION | CHANGE | EVENT | HIERARCHY \
         | VALUE | HELP | ENTITY | EARLY | LATE | DRAFT | AUGMENT | PRECHECK | SAVE | MODIFY \
         | NUMBERING | EVENTS",
    ),
    (
        "rap_type",
        None,
        "(TABLE | STRUCTURE | REQUEST | RESPONSE) FOR <rap_type_word>+ <type> [^'~' ^<id>]",
    ),
    (
        "type_spec",
        Some(K::TypeSpec),
        "REF TO <type> \
         | <rap_type> \
         | [<table_kind>] TABLE [OF [REF TO] <type>] <table_key>* \
         | RANGE OF <type> [INITIAL SIZE <expr>] \
         | LINE OF <type> \
         | <type>",
    ),
    (
        "like_spec",
        Some(K::TypeSpec),
        "REF TO <operand> \
         | [<table_kind>] TABLE OF [REF TO] <operand> <table_key>* \
         | RANGE OF <operand> [INITIAL SIZE <expr>] \
         | LINE OF <operand> \
         | <operand>",
    ),
    ("typing", None, "TYPE <type_spec> | LIKE <like_spec>"),
    // ---- declarations --------------------------------------------------
    ("value_spec", None, "VALUE (IS INITIAL | <expr>)"),
    (
        "decl_add",
        None,
        "<typing> | <value_spec> | READ-ONLY | LENGTH <expr> | DECIMALS <expr> \
         | OCCURS <expr> | WITH HEADER LINE | BOXED \
         | WITH INDICATORS <id> [TYPE <type> | AS BITFIELD] | CLIENT SPECIFIED <id> \
         | <lob_handle> | <table_key>",
    ),
    (
        "decl",
        Some(K::Declaration),
        "BEGIN OF COMMON PART [<id>] \
         | END OF COMMON PART [<id>] \
         | BEGIN OF ENUM <id> [STRUCTURE <id>] [BASE TYPE <type>] \
         | END OF ENUM <id> [STRUCTURE <id>] \
         | BEGIN OF MESH <id> \
         | END OF MESH <id> \
         | BEGIN OF <id> [READ-ONLY] [OCCURS <expr>] [WITH HEADER LINE] \
         | END OF <id> [VALID BETWEEN <id> AND <id>] \
         | <id> [<len>] <decl_add>* (ASSOCIATION <id> TO <id> ON <cond> [USING KEY <id>])*",
    ),
    (
        "lob_handle",
        None,
        "(READER | WRITER | LOCATOR | LOB HANDLE) FOR (ALL [OTHER] [BLOB | CLOB] COLUMNS \
         | COLUMNS (!(READER | WRITER | LOCATOR | LOB) <id>)+)",
    ),
    (
        "include_type",
        None,
        "INCLUDE (TYPE | STRUCTURE) <type> [AS <id> [RENAMING WITH SUFFIX <id>]] \
         [RENAMING WITH SUFFIX <id>]",
    ),
    // ---- methods and events --------------------------------------------
    (
        "param",
        Some(K::Parameter),
        "(VALUE | REFERENCE) <paren_id> [<typing>] [OPTIONAL | DEFAULT <expr>] \
         | !(<meth_kw> !(TYPE | LIKE)) <id> [<typing>] [OPTIONAL | DEFAULT <expr>]",
    ),
    (
        "rap_word",
        None,
        "MODIFY | READ | LOCK | NUMBERING | DETERMINE | VALIDATE | PRECHECK | FEATURES \
         | INSTANCE | GLOBAL | AUTHORIZATION | ON | SAVE | ENTITY | EVENT | ACTION | CREATE \
         | UPDATE | DELETE | FUNCTION | DETERMINATION | VALIDATION | MODIFY | BEHAVIOR \
         | VALUE HELP",
    ),
    (
        "meth_add",
        None,
        "ABSTRACT | FINAL | REDEFINITION | DEFAULT (IGNORE | FAIL) | FOR TESTING \
         | FOR EVENT <id> OF <type> \
         | AMDP OPTIONS (READ-ONLY | CDS SESSION CLIENT (CURRENT | DEPENDENT | <id>) \
                         | CLIENT INDEPENDENT)+ \
         | FOR <rap_word>* !(<meth_kw> !(TYPE | LIKE)) <type> \
         | FOR <rap_word>+ \
         | (IMPORTING | EXPORTING | CHANGING) <param>* \
         | RETURNING VALUE <paren_id> <typing> \
         | RAISING (RESUMABLE ^'(' ^<type> ^')' | <type>)+ \
         | EXCEPTIONS <id>+ \
         | (REQUEST | RESULT | LINK | FULL) <id> \
         | PREFERRED PARAMETER <id> \
         | FOR TABLE FUNCTION <type> \
         | <param>",
    ),
    (
        "meth_kw",
        None,
        "IMPORTING | EXPORTING | CHANGING | RETURNING | RAISING | EXCEPTIONS | REQUEST | RESULT \
         | LINK | FULL | ABSTRACT | FINAL | REDEFINITION | DEFAULT | FOR | PREFERRED",
    ),
    // ---- open sql ------------------------------------------------------
    ("sql_field", Some(K::SqlField), "<sql_expr> [AS <id>]"),
    (
        "sql_fields",
        Some(K::SqlFieldList),
        "'*' | <sql_field> ((',' | !<sql_clause_kw>) <sql_field>)*",
    ),
    (
        "sql_clause_kw",
        None,
        "FROM | INTO | APPENDING | WHERE | GROUP | HAVING | ORDER | UP | FIELDS | FOR \
         | UNION | INTERSECT | EXCEPT | BYPASSING | CLIENT | CONNECTION | PACKAGE | OFFSET \
         | USING | WITH | INNER | LEFT | RIGHT | CROSS | JOIN | ON | AS | SINGLE | DISTINCT",
    ),
    (
        "sql_target",
        None,
        "'@' ^'(' <expr> ')' | '@' ^<target> | <target>",
    ),
    (
        "sql_into",
        Some(K::SqlInto),
        "INTO (CORRESPONDING FIELDS OF TABLE | TABLE | CORRESPONDING FIELDS OF) [NEW] <sql_target> \
         [EXTENDED RESULT <sql_target>] [<sql_indicators>] \
         | INTO ^'(' [NEW] <sql_target> (',' [NEW] <sql_target>)* ')' \
         | INTO '(' [NEW] <sql_target> (',' [NEW] <sql_target>)* ')' \
         | INTO [NEW] <sql_target> [<sql_indicators>] \
         | APPENDING (CORRESPONDING FIELDS OF TABLE | TABLE) [NEW] <sql_target>",
    ),
    (
        "sql_indicators",
        None,
        "INDICATORS ([NOT] NULL (STRUCTURE | BITFIELD) <id> | <dyn>)",
    ),
    (
        "sql_order",
        Some(K::SqlOrderBy),
        "ORDER BY (PRIMARY KEY | <dyn> | <sql_expr> [ASCENDING | DESCENDING] \
         ([','] <sql_expr> [ASCENDING | DESCENDING])*)",
    ),
    (
        "sql_clause",
        None,
        "SINGLE [FOR UPDATE [NOWAIT]] | DISTINCT \
         | FROM <sql_source> \
         | FIELDS [DISTINCT] <sql_fields> \
         | <sql_into> \
         | FOR ALL ENTRIES IN ['@'] <operand> \
         | WHERE <sql_cond> \
         | GROUP BY (GROUPING SETS <balanced> | <dyn> | <sql_expr> (',' <sql_expr>)* | <sql_expr>+) \
         | HAVING <sql_cond> \
         | <sql_order> \
         | UP TO <sql_expr> ROWS \
         | OFFSET <sql_expr> \
         | PACKAGE SIZE <sql_expr> \
         | OPTIONS \
         | FOR UPDATE [NOWAIT] \
         | '%_HINTS' (!<sql_clause_kw> <id> <sql_expr>)+ \
         | CREATING (<dyn> | ((READER | LOCATOR) FOR (ALL [OTHER] [BLOB | CLOB] COLUMNS \
           | COLUMNS (!(READER | LOCATOR | INTO | WHERE | FROM) <id>)+))+) \
         | BYPASSING BUFFER \
         | CLIENT SPECIFIED (<id> ^'~' ^<id> | <dyn>) \
         | <sql_client> \
         | CONNECTION <sql_conn> \
         | WITH PRIVILEGED ACCESS \
         | PRIVILEGED ACCESS \
         | ( UNION [ALL | DISTINCT] | INTERSECT [DISTINCT] | EXCEPT [DISTINCT] ) \
           ( '(' <sql_select> ')' | <sql_select> )",
    ),
    (
        "sql_select",
        Some(K::SqlSelect),
        "SELECT [SINGLE [FOR UPDATE [NOWAIT]]] [DISTINCT] (&FROM | <sql_fields>) <sql_clause>*",
    ),
    (
        "sql_subquery",
        Some(K::SqlSelect),
        "SELECT [SINGLE] [DISTINCT] (&FROM | <sql_fields>) <sql_clause>*",
    ),
    (
        "sql_cte",
        Some(K::SqlCte),
        "^'+' <id> [^'(' <id> (',' <id>)* ')'] AS '(' <sql_select> ')' \
         <cte_add>* | <id> [^'(' <id> (',' <id>)* ')'] AS '(' <sql_select> ')' <cte_add>*",
    ),
    (
        "cte_add",
        None,
        "WITH ASSOCIATIONS <balanced> | WITH HIERARCHY (<dyn> | <type>)",
    ),
    (
        "sql_client",
        None,
        "CLIENT SPECIFIED | USING (CLIENT <sql_expr> | CLIENTS IN (T000 | <sql_expr>) | ALL CLIENTS)",
    ),
    ("sql_conn", None, "<dyn> | '@' <operand> | <id> (^<any>)*"),
    ("sql_set", None, "<sql_set_item> ([','] <sql_set_item>)*"),
    (
        "sql_set_item",
        Some(K::SqlField),
        "<dyn> | <sql_expr> '=' <sql_expr>",
    ),
    // ---- rap / eml -----------------------------------------------------
    (
        "eml_fields",
        None,
        "FIELDS '(' <id>* ')' WITH <operand> \
         | FROM <operand> | WITH <operand> | ALL FIELDS WITH <operand> | SET FIELDS WITH <operand>",
    ),
    (
        "eml_op",
        None,
        "CREATE [BY <id>] [AUTO FILL CID] <eml_fields>* \
         | CREATE BY <id> <eml_fields>* \
         | UPDATE <eml_fields>* \
         | DELETE FROM <operand> \
         | EXECUTE <id> [AUTO FILL CID] (FROM <operand> | <eml_fields>) \
         | RELATING TO <operand> BY <operand> \
         | AUTO FILL CID <eml_fields>* \
         | (FIELDS '(' <id>* ')' | ALL FIELDS | FROM) WITH <operand> \
         | BY <id> (FIELDS '(' <id>* ')' | ALL FIELDS) WITH <operand> \
         | BY <id> FROM <operand> \
         | <eml_fields> \
         | RESULT <target> | LINK <target> | FULL <target> | REQUEST <operand>",
    ),
    (
        "eml_entity",
        Some(K::EmlEntity),
        "ENTITY [IN LOCAL MODE | <eml_priv>] <type> <eml_op>+ \
         | ENTITIES OF <type> [IN LOCAL MODE | <eml_priv>] (ENTITY <type> <eml_op>+)+ \
         | ENTITY <type>",
    ),
    ("eml_priv", None, "[FORWARDING] PRIVILEGED"),
    (
        "get_permissions_query",
        None,
        "ENTITY <type> [FROM <expr>] REQUEST <expr> RESULT <target>",
    ),
    (
        "eml_response",
        None,
        "(FAILED | REPORTED | MAPPED | RESULT | LINK) <target> | RESPONSE OF <type> <eml_response>+",
    ),
    // ---- write / list --------------------------------------------------
    ("write_pos", None, "AT (<pos> | <dyn>) | <pos> | <dyn>"),
    (
        "write_opt",
        None,
        "COLOR [=] (OFF | <expr>) [INTENSIFIED [OFF]] [INVERSE [OFF]] | INTENSIFIED [OFF | ON] \
         | INVERSE [OFF | ON] | HOTSPOT [OFF | ON] | INPUT [OFF | ON] | FRAMES [OFF | ON] \
         | RESET | NO-GAP | NO-ZERO | NO-SIGN | NO-GROUPING | LEFT-JUSTIFIED | CENTERED \
         | RIGHT-JUSTIFIED | EXPONENT <expr> | DECIMALS <expr> | ROUND <expr> | CURRENCY <expr> \
         | UNIT <expr> | USING (EDIT MASK <expr> | NO EDIT MASK) | (DD/MM/YY | MM/DD/YY \
         | DD/MM/YYYY | MM/DD/YYYY | DDMMYY | MMDDYY | YYMMDD) | AS (CHECKBOX | SYMBOL | ICON \
         | LINE) | QUICKINFO <expr> | TIME ZONE <expr> | STYLE <expr> | ENVIRONMENT TIME FORMAT \
         | UNDER <operand> | LIKE <id>",
    ),
];

/// Statement grammars, tried in this order.
pub(crate) const STATEMENTS: &[(K, &str)] = &[
    // ---- program introduction ------------------------------------------
    (
        K::ReportStmt,
        "REPORT [<id>] (NO STANDARD PAGE HEADING | LINE-SIZE <int> | LINE-COUNT <int> [<len>] \
         | MESSAGE-ID <id> | DEFINING DATABASE <id> | REDUCED FUNCTIONALITY)*",
    ),
    (
        K::ProgramStmt,
        "PROGRAM [<id>] (NO STANDARD PAGE HEADING | LINE-SIZE <int> | LINE-COUNT <int> [<len>] \
         | MESSAGE-ID <id> | DEFINING DATABASE <id> | REDUCED FUNCTIONALITY)*",
    ),
    (
        K::FunctionPoolStmt,
        "FUNCTION-POOL <id> (NO STANDARD PAGE HEADING | LINE-SIZE <int> | LINE-COUNT <int> \
         | MESSAGE-ID <id>)*",
    ),
    (K::ClassPoolStmt, "CLASS-POOL [MESSAGE-ID <id>]"),
    (K::InterfacePoolStmt, "INTERFACE-POOL"),
    (K::TypePoolStmt, "TYPE-POOL <id>"),
    (K::TypePoolsStmt, "TYPE-POOLS <id>"),
    (K::IncludeTypeStmt, "<include_type>"),
    (K::IncludeStmt, "INCLUDE <id> [IF FOUND]"),
    // ---- declarations --------------------------------------------------
    (K::DataStmt, "DATA <decl>"),
    (K::ClassDataStmt, "CLASS-DATA <decl>"),
    (K::StaticsStmt, "STATICS <decl>"),
    (K::ConstantsStmt, "CONSTANTS <decl>"),
    (K::TypesStmt, "TYPES <decl>"),
    (K::LocalStmt, "LOCAL <operand>"),
    (
        K::FieldSymbolStmt,
        "FIELD-SYMBOLS <id> [<typing> | STRUCTURE <type> DEFAULT <operand>]",
    ),
    (K::TablesStmt, "TABLES <id>"),
    (K::NodesStmt, "NODES <id> [TYPE <type>]"),
    (K::RangesStmt, "RANGES <id> FOR <operand> [OCCURS <expr>]"),
    (K::FieldGroupsStmt, "FIELD-GROUPS <id>"),
    (
        K::InfotypesStmt,
        "INFOTYPES <int> [NAME <id>] [OCCURS <int>] [MODE N] [VALID FROM <id> TO <id>]",
    ),
    (
        K::ControlsStmt,
        "CONTROLS <id> TYPE (TABLEVIEW | TABSTRIP) [USING SCREEN <expr>]",
    ),
    (
        K::ParametersStmt,
        "(PARAMETERS | PARAMETER) <id> [<len>] (<typing> | OBLIGATORY | DEFAULT <expr> \
         | LOWER CASE | AS CHECKBOX | AS LISTBOX | RADIOBUTTON GROUP <id> | VISIBLE LENGTH <expr> \
         | MEMORY ID <id> | MATCHCODE OBJECT <id> | MODIF ID <id> | USER-COMMAND <id> \
         | NO-DISPLAY | VALUE CHECK | FOR (TABLE | NODE) <id> | AS SEARCH PATTERN \
         | DECIMALS <expr> | LENGTH <expr> | HELP-REQUEST | VALUE-REQUEST)*",
    ),
    (
        K::SelectOptionsStmt,
        "SELECT-OPTIONS <id> FOR <operand> (NO-EXTENSION | NO INTERVALS | OBLIGATORY \
         | DEFAULT <expr> [TO <expr>] [OPTION (EQ | NE | CP | NP | GE | LT | LE | GT | BT | NB | <id>)] [SIGN (I | E | <id>)] | MEMORY ID <id> \
         | MATCHCODE OBJECT <id> | MODIF ID <id> | LOWER CASE | NO-DISPLAY \
         | VISIBLE LENGTH <expr> | HELP-REQUEST | VALUE-REQUEST [FOR (LOW | HIGH)] \
         | NO DATABASE SELECTION)*",
    ),
    (K::SelectionScreenStmt, "SELECTION-SCREEN <any>*"),
    // ---- classes and interfaces ----------------------------------------
    (
        K::ClassDeferredStmt,
        "CLASS <id> DEFINITION (DEFERRED [PUBLIC] [FOR TESTING] | LOAD)",
    ),
    (
        K::ClassLocalFriendsStmt,
        "CLASS <id> DEFINITION LOCAL FRIENDS <type>+",
    ),
    (
        K::ClassDefinitionStmt,
        "CLASS <id> DEFINITION (PUBLIC | ABSTRACT | FINAL | CREATE (PUBLIC | PROTECTED | PRIVATE) \
         | SHARED MEMORY ENABLED | FOR TESTING | FOR BEHAVIOR OF <type> | INHERITING FROM <type> \
         | RISK LEVEL (CRITICAL | DANGEROUS | HARMLESS) | DURATION (SHORT | MEDIUM | LONG) \
         | GLOBAL FRIENDS <friend>+ | FRIENDS <friend>+ | FOR EVENTS OF <type>)*",
    ),
    (K::ClassImplementationStmt, "CLASS <id> IMPLEMENTATION"),
    (K::EndClassStmt, "ENDCLASS"),
    (
        K::InterfaceDeferredStmt,
        "INTERFACE <id> (DEFERRED [PUBLIC] | LOAD)",
    ),
    (K::InterfaceStmt, "INTERFACE <id> [PUBLIC]"),
    (K::EndInterfaceStmt, "ENDINTERFACE"),
    (K::PublicSectionStmt, "PUBLIC SECTION"),
    (K::ProtectedSectionStmt, "PROTECTED SECTION"),
    (K::PrivateSectionStmt, "PRIVATE SECTION"),
    (
        K::InterfacesStmt,
        "INTERFACES <type> (ABSTRACT METHODS <meth_name>+ | FINAL METHODS <meth_name>+ | ALL METHODS (ABSTRACT | FINAL) \
         | DATA VALUES (<id> '=' <expr>)+ | PARTIALLY IMPLEMENTED)*",
    ),
    (K::AliasesStmt, "ALIASES <id> FOR <meth_name>"),
    (K::MethodsStmt, "METHODS <meth_name> <meth_add>*"),
    (K::ClassMethodsStmt, "CLASS-METHODS <meth_name> <meth_add>*"),
    (K::EventsStmt, "EVENTS <id> [EXPORTING <param>+]"),
    (K::ClassEventsStmt, "CLASS-EVENTS <id> [EXPORTING <param>+]"),
    (
        K::MethodStmt,
        "METHOD <meth_name> [BY (DATABASE (PROCEDURE | FUNCTION | GRAPH WORKSPACE) \
         FOR (HDB | <id>) LANGUAGE (SQLSCRIPT | SQL | LLANG | GRAPH | <id>) (OPTIONS (READ-ONLY | DETERMINISTIC | SUPPRESS SYNTAX ERRORS \
         | CDS SESSION CLIENT (CURRENT | DEPENDENT | <id>))+ | USING <type>+)* \
         | KERNEL MODULE <any>+)]",
    ),
    (K::EndMethodStmt, "ENDMETHOD"),
    // ---- procedures ----------------------------------------------------
    (
        K::FormStmt,
        "FORM <id> (IMPLEMENTATION | ((TABLES | USING | CHANGING) <form_param>+ | RAISING (RESUMABLE ^'(' ^<type> ^')' | <type>)+)*)",
    ),
    (
        K::FormDefinitionStmt,
        "FORM <id> DEFINITION ((TABLES | USING | CHANGING) <form_param>+ | RAISING (RESUMABLE ^'(' ^<type> ^')' | <type>)+)*",
    ),
    (K::EndFormStmt, "ENDFORM"),
    (K::FunctionStmt, "FUNCTION <id>"),
    (K::EndFunctionStmt, "ENDFUNCTION"),
    (K::ModuleStmt, "MODULE <id> [INPUT | OUTPUT]"),
    (K::EndModuleStmt, "ENDMODULE"),
    (
        K::PerformStmt,
        "PERFORM <expr> OF <id>+ \
         | PERFORM (<dyn> | <id> ^'(' ^<id> ^')' | <id> IN PROGRAM [<id> | <dyn>] | <id>) \
         [IN PROGRAM [<id> | <dyn>]] [IF FOUND] \
         ((TABLES | USING | CHANGING) (!(TABLES | USING | CHANGING | ON | IF) <expr>)+ \
         | ON COMMIT [LEVEL <expr>] | ON ROLLBACK | IF FOUND)*",
    ),
    (K::DefineStmt, "DEFINE <id>"),
    (K::EndOfDefinitionStmt, "END-OF-DEFINITION"),
    // ---- event blocks --------------------------------------------------
    (K::LoadOfProgramStmt, "LOAD-OF-PROGRAM"),
    (K::InitializationStmt, "INITIALIZATION"),
    (K::StartOfSelectionStmt, "START-OF-SELECTION"),
    (K::EndOfSelectionStmt, "END-OF-SELECTION"),
    (
        K::AtSelectionScreenStmt,
        "AT SELECTION-SCREEN [OUTPUT | ON (VALUE-REQUEST FOR <operand> | HELP-REQUEST FOR <operand> \
         | RADIOBUTTON GROUP <id> | BLOCK <id> | END OF <operand> | EXIT-COMMAND | <operand>) \
         | ON EXIT-COMMAND]",
    ),
    (K::AtLineSelectionStmt, "AT LINE-SELECTION"),
    (K::AtUserCommandStmt, "AT USER-COMMAND"),
    (K::TopOfPageStmt, "TOP-OF-PAGE [DURING LINE-SELECTION]"),
    (K::EndOfPageStmt, "END-OF-PAGE"),
    // ---- control structures --------------------------------------------
    (K::IfStmt, "IF <cond>"),
    (K::ElseIfStmt, "ELSEIF <cond>"),
    (K::ElseStmt, "ELSE"),
    (K::EndIfStmt, "ENDIF"),
    (K::CaseTypeStmt, "CASE TYPE OF <expr>"),
    (K::CaseStmt, "CASE <expr>"),
    (K::WhenTypeStmt, "WHEN TYPE <type> [INTO <target>]"),
    (K::WhenOthersStmt, "WHEN OTHERS"),
    (K::WhenStmt, "WHEN <expr> (OR <expr>)*"),
    (K::EndCaseStmt, "ENDCASE"),
    (
        K::DoStmt,
        "DO [<expr> TIMES] [VARYING <target> FROM <operand> NEXT <operand> [RANGE <operand>]]*",
    ),
    (K::EndDoStmt, "ENDDO"),
    (
        K::WhileStmt,
        "WHILE <cond> [VARYING <target> FROM <operand> NEXT <operand> [RANGE <operand>]]*",
    ),
    (K::EndWhileStmt, "ENDWHILE"),
    (K::LoopAtScreenStmt, "LOOP AT SCREEN [INTO <target>]"),
    (
        K::LoopStmt,
        "LOOP [AT (GROUP <operand> | <operand>) <loop_add>*]",
    ),
    (K::EndLoopStmt, "ENDLOOP"),
    (K::TryStmt, "TRY"),
    (
        K::CatchStmt,
        "CATCH [BEFORE UNWIND] (!INTO <type>)+ [INTO <target>]",
    ),
    (K::CleanupStmt, "CLEANUP [INTO <target>]"),
    (K::EndTryStmt, "ENDTRY"),
    (
        K::CatchSystemExceptionsStmt,
        "CATCH SYSTEM-EXCEPTIONS (<id> '=' <expr>)+",
    ),
    (K::EndCatchStmt, "ENDCATCH"),
    (
        K::AtStmt,
        "AT (NEW <operand> | END OF <operand> | FIRST | LAST | <id> [WITH <id>])",
    ),
    (K::EndAtStmt, "ENDAT"),
    (K::OnChangeStmt, "ON CHANGE OF <operand> (OR <operand>)*"),
    (K::EndOnStmt, "ENDON"),
    (K::ProvideStmt, "PROVIDE (!BETWEEN <any>)+ BETWEEN <any>+"),
    (K::EndProvideStmt, "ENDPROVIDE"),
    (K::EndSelectStmt, "ENDSELECT"),
    (K::EndWithStmt, "ENDWITH"),
    (K::ExecSqlStmt, "EXEC SQL [PERFORMING <id>]"),
    (K::EndExecStmt, "ENDEXEC"),
    (K::TestSeamStmt, "TEST-SEAM <id>"),
    (K::EndTestSeamStmt, "END-TEST-SEAM"),
    (K::TestInjectionStmt, "TEST-INJECTION <id>"),
    (K::EndTestInjectionStmt, "END-TEST-INJECTION"),
    (
        K::EnhancementPointStmt,
        "ENHANCEMENT-POINT <id> SPOTS <id>+ [STATIC] [INCLUDE BOUND]",
    ),
    (
        K::EnhancementSectionStmt,
        "ENHANCEMENT-SECTION <id> SPOTS <id>+ [STATIC] [INCLUDE BOUND]",
    ),
    (K::EndEnhancementSectionStmt, "END-ENHANCEMENT-SECTION"),
    (K::EnhancementStmt, "ENHANCEMENT <int> <id>"),
    (K::EndEnhancementStmt, "ENDENHANCEMENT"),
    (K::EnhancementOptionsStmt, "ENHANCEMENT-OPTIONS <any>*"),
    // ---- leaving and jumping -------------------------------------------
    (K::ReturnStmt, "RETURN [<expr>]"),
    (K::ExitStmt, "EXIT [FROM (STEP-LOOP | SQL)]"),
    (K::CheckStmt, "CHECK (SELECT-OPTIONS | <cond>)"),
    (K::ContinueStmt, "CONTINUE"),
    (K::StopStmt, "STOP"),
    (K::RejectStmt, "REJECT [<operand>]"),
    (K::ResumeStmt, "RESUME"),
    (K::RetryStmt, "RETRY"),
    (
        K::LeaveStmt,
        "LEAVE (PROGRAM | TO TRANSACTION <expr> [AND SKIP FIRST SCREEN] | TO LIST-PROCESSING \
         [AND RETURN TO SCREEN <expr>] | LIST-PROCESSING | SCREEN | TO SCREEN <expr> \
         | TO CURRENT TRANSACTION)?",
    ),
    (
        K::RaiseExceptionStmt,
        "RAISE ([RESUMABLE] EXCEPTION | SHORTDUMP) (TYPE <type> (<param_groups> | MESSAGE <message_spec> \
         | WITH (!EXPORTING <expr>)+ | USING MESSAGE)* | <expr>)",
    ),
    (
        K::RaiseEntityEventStmt,
        "RAISE ENTITY EVENT <type> [^'~' ^<id>] FROM <operand>",
    ),
    (
        K::RaiseEventStmt,
        "RAISE EVENT <meth_name> [<param_groups>]",
    ),
    (K::RaiseStmt, "RAISE <id>"),
    (
        K::BreakPointStmt,
        "BREAK-POINT [ID <id> | AT NEXT APPLICATION STATEMENT | <expr>]",
    ),
    (K::BreakStmt, "BREAK <id>"),
    (
        K::LogPointStmt,
        "LOG-POINT ID <id> [SUBKEY <expr>] [FIELDS <expr>+]",
    ),
    (
        K::AssertStmt,
        "ASSERT [[ID <id> [SUBKEY <expr>]] [FIELDS (!CONDITION <expr>)+] CONDITION] <cond>",
    ),
    // ---- calls ---------------------------------------------------------
    (
        K::CallDatabaseProcedureStmt,
        "CALL DATABASE PROCEDURE (<dyn> | <type>) [CONNECTION (<dyn> | <id>)] \
         (EXPORTING <fm_params> | IMPORTING <fm_params> | PARAMETER-TABLE <operand>)*",
    ),
    (
        K::CallMethodStmt,
        "CALL METHOD (<operand> | <dyn>) [<param_groups> | PARAMETER-TABLE <operand> \
         [EXCEPTION-TABLE <operand>] | EXCEPTION-TABLE <operand>]",
    ),
    (
        K::CallMethodOleStmt,
        "CALL METHOD OF <operand> <expr> [= <target>] [NO FLUSH] [QUEUE-ONLY] \
         [EXPORTING (<id> '=' <expr>)+]",
    ),
    (
        K::CallFunctionStmt,
        "CALL FUNCTION <expr> (STARTING NEW TASK <expr> | IN UPDATE TASK | IN BACKGROUND TASK \
         | IN BACKGROUND UNIT <expr> | AS SEPARATE UNIT | DESTINATION [IN GROUP] <expr> \
         | IN REMOTE SESSION <expr> \
         | (PERFORMING <id> | CALLING (&(<id> ^<any> ^<id> ON) <operand> | <meth_name>)) ON END OF TASK \
         | EXPORTING <fm_params> | IMPORTING <fm_params> | TABLES <fm_params> \
         | CHANGING <fm_params> | EXCEPTIONS <fm_exc>+ | PARAMETER-TABLE <operand> \
         | EXCEPTION-TABLE <operand> | KEEPING LOGICAL UNIT OF WORK)*",
    ),
    (
        K::CallTransactionStmt,
        "CALL TRANSACTION <expr> (WITH AUTHORITY-CHECK | WITHOUT AUTHORITY-CHECK \
         | AND SKIP FIRST SCREEN | USING <operand> | MODE <expr> | UPDATE <expr> \
         | OPTIONS FROM <operand> | MESSAGES INTO <target>)*",
    ),
    (
        K::CallScreenStmt,
        "CALL SCREEN <expr> [STARTING AT <expr> <expr> [ENDING AT <expr> <expr>]]",
    ),
    (
        K::CallSelectionScreenStmt,
        "CALL SELECTION-SCREEN <expr> [STARTING AT <expr> <expr> [ENDING AT <expr> <expr>]] \
         [USING SELECTION-SET <expr>]",
    ),
    (
        K::CallTransformationStmt,
        "CALL TRANSFORMATION (<dyn> | <id>) (SOURCE ((XML | JSON) <expr> | (<id> '=' <expr> | <dyn>)+) \
         | RESULT ((XML | JSON) <target> | (<id> '=' <target> | <dyn>)+) | PARAMETERS ((<id> '=' <expr>)+ | <dyn>) \
         | OBJECTS ((<id> '=' <expr>)+ | <dyn>) | OPTIONS (<id> '=' <expr>)+)*",
    ),
    (
        K::CallBadiStmt,
        "CALL BADI (<operand> | <dyn>) [<param_groups>]",
    ),
    (K::CallKernelStmt, "CALL <lit> <any>*"),
    (
        K::CallDialogStmt,
        "CALL DIALOG <expr> [AND SKIP FIRST SCREEN] [EXPORTING (<id> FROM <expr> | <id>)+] \
         [IMPORTING (<id> TO <target> | <id>)+] [USING <operand> [MODE <expr>]]",
    ),
    (
        K::CallCustomerFunctionStmt,
        "CALL CUSTOMER-FUNCTION <lit> (EXPORTING <fm_params> | IMPORTING <fm_params> \
         | TABLES <fm_params> | CHANGING <fm_params> | EXCEPTIONS <fm_exc>+)*",
    ),
    (
        K::SubmitStmt,
        "SUBMIT (<dyn> | <id>) (AND RETURN | VIA SELECTION-SCREEN | USING SELECTION-SCREEN <expr> \
         | USING SELECTION-SET <expr> | USING SELECTION-SETS OF PROGRAM <expr> \
         | WITH SELECTION-TABLE <operand> | WITH FREE SELECTIONS <operand> \
         | WITH <id> (IN | <comp_op>) <expr> [SIGN <expr>] \
         | WITH <id> BETWEEN <expr> AND <expr> [SIGN <expr>] \
         | EXPORTING LIST TO MEMORY | TO SAP-SPOOL | SPOOL PARAMETERS <operand> \
         | ARCHIVE PARAMETERS <operand> | WITHOUT SPOOL DYNPRO | LINE-SIZE <expr> \
         | LINE-COUNT <expr> | [USER <expr>] VIA JOB <expr> NUMBER <expr> [LANGUAGE <expr>] \
         | <dyn>)*",
    ),
    (
        K::SetHandlerStmt,
        "SET HANDLER (!FOR <operand>)+ [FOR (ALL INSTANCES | <operand>)] [ACTIVATION <expr>]",
    ),
    (K::SetScreenStmt, "SET SCREEN <expr>"),
    (
        K::SetPfStatusStmt,
        "SET PF-STATUS <expr> [EXCLUDING <operand>] [OF PROGRAM <expr>] [IMMEDIATELY]",
    ),
    (
        K::SetTitlebarStmt,
        "SET TITLEBAR <expr> [OF PROGRAM <expr>] [WITH <expr>+]",
    ),
    (
        K::SetCursorStmt,
        "SET CURSOR (FIELD <expr> [LINE <expr>] [OFFSET <expr>] | LINE <expr> [OFFSET <expr>] \
         | <expr> <expr>)",
    ),
    (K::SetParameterStmt, "SET PARAMETER ID <expr> FIELD <expr>"),
    (
        K::GetParameterStmt,
        "GET PARAMETER ID <expr> FIELD <target>",
    ),
    (K::SetBitStmt, "SET BIT <expr> OF <target> [TO <expr>]"),
    (K::GetBitStmt, "GET BIT <expr> OF <expr> INTO <target>"),
    (K::SetCountryStmt, "SET COUNTRY <expr>"),
    (
        K::SetLocaleStmt,
        "SET LOCALE LANGUAGE <expr> [COUNTRY <expr>] [MODIFIER <expr>]",
    ),
    (
        K::GetLocaleStmt,
        "GET LOCALE LANGUAGE <target> COUNTRY <target> MODIFIER <target>",
    ),
    (K::SetLanguageStmt, "SET LANGUAGE <expr>"),
    (K::SetUpdateTaskStmt, "SET UPDATE TASK LOCAL"),
    (K::SetBlankLinesStmt, "SET BLANK LINES (ON | OFF)"),
    (K::SetExtendedCheckStmt, "SET EXTENDED CHECK (ON | OFF)"),
    (
        K::SetRunTimeStmt,
        "SET RUN TIME (ANALYZER (ON | OFF) | CLOCK RESOLUTION (HIGH | LOW))",
    ),
    (K::GetRunTimeStmt, "GET RUN TIME FIELD <target>"),
    (K::SetMarginStmt, "SET MARGIN <expr> [<expr>]"),
    (
        K::SetLeftScrollStmt,
        "SET LEFT SCROLL-BOUNDARY [COLUMN <expr>]",
    ),
    (K::SetUserCommandStmt, "SET USER-COMMAND <expr>"),
    (K::SetHoldDataStmt, "SET HOLD DATA (ON | OFF)"),
    (
        K::SetDatasetStmt,
        "SET DATASET <expr> (POSITION (END OF FILE | <expr>) | ATTRIBUTES <expr>)",
    ),
    (
        K::GetDatasetStmt,
        "GET DATASET <expr> (POSITION <target> | ATTRIBUTES <target>)+",
    ),
    (
        K::SetPropertyStmt,
        "SET PROPERTY OF <operand> <expr> '=' <expr> [NO FLUSH] [EXPORTING (<id> '=' <expr>)+]",
    ),
    (
        K::GetPropertyStmt,
        "GET PROPERTY OF <operand> <expr> '=' <target> [NO FLUSH] [QUEUE-ONLY] [EXPORTING (<id> '=' <expr>)+]",
    ),
    (K::FreeObjectStmt, "FREE OBJECT <operand> [NO FLUSH]"),
    (
        K::GetTimeStmt,
        "GET TIME (STAMP FIELD <target> | [FIELD <target>])",
    ),
    (
        K::GetReferenceStmt,
        "GET REFERENCE OF <operand> INTO <target>",
    ),
    (
        K::GetBadiStmt,
        "GET BADI <target> (TYPE <dyn> | FILTERS (<id> '=' <expr>)+ | FILTER-TABLE <operand> \
         | CONTEXT <operand>)*",
    ),
    (
        K::GetCursorStmt,
        "GET CURSOR (FIELD <target> | LINE <target> | OFFSET <target> | VALUE <target> \
         | LENGTH <target> | AREA <target>)+",
    ),
    (
        K::GetPfStatusStmt,
        "GET PF-STATUS <target> [PROGRAM <target>] [EXCLUDING <target>]",
    ),
    (
        K::GetPermissionsStmt,
        "GET PERMISSIONS [[FORWARDING] PRIVILEGED] \
         [ONLY ((GLOBAL | INSTANCE) [FEATURES | AUTHORIZATION] | FEATURES | AUTHORIZATION | <dyn>)] \
         (OF <type> <get_permissions_query>+ | OPERATIONS <expr> | <get_permissions_query>) \
         (FAILED <target> | REPORTED <target>)*",
    ),
    (
        K::SetLocksStmt,
        "SET LOCKS (OF <type> (ENTITY <type> FROM <expr>)+ | ENTITY <type> FROM <expr> | <operand>) \
         (FAILED <target> | REPORTED <target>)*",
    ),
    (K::GetNodeStmt, "GET <id> [LATE] [FIELDS <id>+]"),
    (K::PutStmt, "PUT <operand>"),
    (
        K::SetAssociationStmt,
        "SET ASSOCIATION <operand> ('=' <expr> | LIKE <operand>)",
    ),
    (
        K::SetFlagsStmt,
        "SET (FLAGS <operand> FROM NAMES | NAMES <operand> FROM FLAGS) <operand> \
         [MAPPING (TYPE <type> | LIKE <operand>)]",
    ),
    // ---- assignments and data processing -------------------------------
    (
        K::MoveStmt,
        "MOVE [EXACT] <expr> (TO | '?TO') <target> [PERCENTAGE <expr> [LEFT | RIGHT]]",
    ),
    (
        K::MoveCorrespondingStmt,
        "MOVE-CORRESPONDING [EXACT] <expr> TO <target> [EXPANDING NESTED TABLES] [KEEPING TARGET LINES]",
    ),
    (
        K::ComputeStmt,
        "COMPUTE [EXACT] <target> ('=' | '?=') <expr>",
    ),
    (
        K::ClearStmt,
        "CLEAR <target> [WITH <expr> [IN (CHARACTER | BYTE) MODE] | WITH NULL]",
    ),
    (K::FreeMemoryStmt, "FREE MEMORY [ID <expr>]"),
    (K::FreeStmt, "FREE <target>"),
    (
        K::RefreshControlStmt,
        "REFRESH CONTROL <expr> FROM SCREEN <expr>",
    ),
    (K::RefreshStmt, "REFRESH <target> [FROM TABLE <operand>]"),
    (
        K::AddCorrespondingStmt,
        "(ADD-CORRESPONDING | SUBTRACT-CORRESPONDING | MULTIPLY-CORRESPONDING \
         | DIVIDE-CORRESPONDING) <operand> TO <target>",
    ),
    (
        K::AddStmt,
        "ADD (<operand> THEN <operand> UNTIL <operand> \
         (GIVING <target> | TO <target> | ACCORDING TO <operand> | RANGE <operand>)+ | <expr> TO <target>)",
    ),
    (K::SubtractStmt, "SUBTRACT <expr> FROM <target>"),
    (K::MultiplyStmt, "MULTIPLY <target> BY <expr>"),
    (K::DivideStmt, "DIVIDE <target> BY <expr>"),
    (
        K::ConcatenateStmt,
        "CONCATENATE [LINES OF] (!INTO <expr>)+ INTO <target> [IN (CHARACTER | BYTE) MODE] \
         [SEPARATED BY <expr>] [RESPECTING BLANKS] [IN (CHARACTER | BYTE) MODE]",
    ),
    (K::CondenseStmt, "CONDENSE <target> [NO-GAPS]"),
    (
        K::SplitStmt,
        "SPLIT <expr> AT <expr> INTO (TABLE <target> | (!IN <target>)+) [IN (CHARACTER | BYTE) MODE]",
    ),
    (
        K::ReplaceStmt,
        "REPLACE (SECTION <section> OF <target> \
         | <replace_find> IN (TABLE <target> | SECTION <section> OF <target> | <target>) \
         | <expr> WITH <expr> INTO <target>) <replace_opt>*",
    ),
    (
        K::FindStmt,
        "FIND <replace_find> IN [TABLE | SECTION <section> OF] <expr> <find_opt>*",
    ),
    (
        K::SearchStmt,
        "SEARCH <operand> FOR <expr> (IN (CHARACTER | BYTE) MODE | STARTING AT <expr> \
         | ENDING AT <expr> | ABBREVIATED | AND MARK)*",
    ),
    (
        K::ShiftStmt,
        "SHIFT <target> (BY <expr> PLACES | UP TO <expr> | LEFT | RIGHT | CIRCULAR \
         | DELETING (LEADING | TRAILING) <expr> | IN (CHARACTER | BYTE) MODE)*",
    ),
    (
        K::TranslateStmt,
        "TRANSLATE <target> (TO (UPPER | LOWER) CASE | USING <expr> \
         | FROM CODE PAGE <expr> TO CODE PAGE <expr> | FROM NUMBER FORMAT <expr> TO NUMBER FORMAT <expr> \
         | (FROM | TO) (CODE PAGE | NUMBER FORMAT) <expr>)+",
    ),
    (
        K::OverlayStmt,
        "OVERLAY <target> WITH <expr> [USING <expr> | ONLY <expr>]",
    ),
    (K::UnpackStmt, "UNPACK <expr> TO <target>"),
    (K::PackStmt, "PACK <expr> TO <target>"),
    (
        K::ConvertStmt,
        "CONVERT (TEXT <expr> INTO SORTABLE CODE <target> \
         | KEY OF <type> FROM [TEMPORARY] <expr> TO <target> \
         | INVERTED-DATE <expr> INTO DATE <target> \
         | DATE <expr> INTO INVERTED-DATE <target> \
         | (DATE <expr> | TIME STAMP <expr> | TIME ZONE <expr> | TIME !(STAMP | ZONE) <expr> \
            | FRACTIONAL SECONDS <expr> | DAYLIGHT SAVING TIME <expr> | UTCLONG <expr> \
            | INTO (DATE <target> | TIME STAMP <target> | TIME !(ZONE | STAMP) <target> \
                    | UTCLONG <target> | DAYLIGHT SAVING TIME <target> \
                    | FRACTIONAL SECONDS <target>)+)+)",
    ),
    (
        K::AssignStmt,
        "ASSIGN (<assign_source>) TO <target> (CASTING [TYPE HANDLE <operand> \
         | TYPE (<dyn> | <type>) | LIKE <operand> | DECIMALS <expr>] | TYPE <dyn> | RANGE <operand> \
         | DECIMALS <expr> | ELSE UNASSIGN)*",
    ),
    (K::UnassignStmt, "UNASSIGN <target>"),
    (
        K::CreateObjectStmt,
        "CREATE OBJECT <target> (AREA HANDLE <operand> | TYPE (<dyn> | <type>) | FOR TESTING \
         | <param_groups> | PARAMETER-TABLE <operand> | EXCEPTION-TABLE <operand> \
         | <lit> | NO FLUSH | QUEUE-ONLY)*",
    ),
    (
        K::CreateDataStmt,
        "CREATE DATA <target> (AREA HANDLE <operand> | TYPE HANDLE <operand> \
         | TYPE (<dyn> | <type_spec_dyn>) | LIKE <like_spec> | LENGTH <expr> | DECIMALS <expr>)*",
    ),
    // ---- internal tables -----------------------------------------------
    (
        K::AppendStmt,
        "APPEND ((INITIAL LINE | LINES OF <expr> [FROM <expr>] [TO <expr> &(TO | STEP | USING)] [STEP <expr>] \
         [USING KEY <key_name>] \
         | <expr>) TO <target> (SORTED BY <operand> | ASSIGNING <target> [CASTING] \
         | REFERENCE INTO <target>)* | <target> [SORTED BY <operand>])",
    ),
    (
        K::InsertInternalStmt,
        "INSERT (INITIAL LINE | LINES OF <expr> [FROM <expr>] [TO <expr> &(INTO | INDEX | STEP | USING)] \
         [STEP <expr>] [USING KEY <key_name>] \
         | <expr>) (INTO TABLE <target> | INTO <target> [INDEX <expr>] | INDEX <expr>) \
         (ASSIGNING <target> [CASTING] | REFERENCE INTO <target> | INDEX <expr>)*",
    ),
    (K::ModifyScreenStmt, "MODIFY SCREEN [FROM <operand>]"),
    // `MODIFY dbtab FROM @( … )`: a host expression makes it a database
    // statement (the expression parser would take `@( … )` as a call)
    (
        K::ModifyDatabaseStmt,
        "MODIFY <sql_source> FROM [TABLE] &'@' <sql_target> \
         (<sql_client> | OPTIONS | CONNECTION <sql_conn> | MAPPING FROM ENTITY)*",
    ),
    (
        K::ModifyInternalStmt,
        "MODIFY ((TABLE <target> | <target> (USING KEY <key_name> | INDEX <expr>)*) \
         FROM <expr> (TRANSPORTING (!(WHERE | ASSIGNING | REFERENCE | USING) (<dyn> | <operand>))+ \
         | WHERE <cond> | USING KEY <key_name> | ASSIGNING <target> [CASTING] \
         | REFERENCE INTO <target> | INDEX <expr>)* | <target> INDEX <expr>)",
    ),
    (
        K::ModifyLineStmt,
        "MODIFY (CURRENT LINE | LINE <expr> [OF (CURRENT PAGE | PAGE <expr>)] [INDEX <expr>]) \
         (LINE VALUE FROM <expr> | FIELD VALUE (<operand> [FROM <expr>])+ \
         | LINE FORMAT <write_opt>+ | FIELD FORMAT (<operand> <write_opt>+)+)*",
    ),
    (
        K::GenerateDynproStmt,
        "GENERATE DYNPRO <expr> <expr> <expr> <expr> ID <expr> MESSAGE <target> (LINE <target> | WORD <target>)*",
    ),
    (K::DeleteDynproStmt, "DELETE DYNPRO <expr>"),
    (
        K::ExportDynproStmt,
        "EXPORT DYNPRO <expr> <expr> <expr> <expr> ID <expr>",
    ),
    (
        K::ImportDynproStmt,
        "IMPORT DYNPRO <target> <target> <target> <target> ID <expr>",
    ),
    // `DELETE dbtab FROM @wa`: a host expression makes it a database statement
    (
        K::DeleteDatabaseStmt,
        "DELETE <sql_source> FROM &'@' <sql_target>",
    ),
    (
        K::DeleteInternalStmt,
        "DELETE (TABLE <target> (FROM <expr> [USING KEY <key_name>] | WITH TABLE KEY [<key_name> COMPONENTS] \
         (<operand> '=' <expr>)+) | ADJACENT DUPLICATES FROM <target> [USING KEY <key_name>] \
         [COMPARING (ALL FIELDS | (!USING <operand>)+)] [USING KEY <key_name>] \
         | <target> (USING KEY <key_name> | FROM <expr> | TO <expr> | STEP <expr> | WHERE <cond> \
         | INDEX <expr>)*)",
    ),
    (
        K::ReadTableStmt,
        "READ TABLE <expr> (<read_key> | INTO <target> | ASSIGNING <target> [CASTING] \
         | REFERENCE INTO <target> | TRANSPORTING (NO FIELDS | ALL FIELDS | (!(INTO | ASSIGNING \
         | REFERENCE | WITH | INDEX | BINARY | USING | FROM | CASTING | WHERE) <operand>)+) \
         | COMPARING (ALL FIELDS | NO FIELDS | (!(INTO | TRANSPORTING) <operand>)+) \
         | BINARY SEARCH | CASTING | ELSE UNASSIGN | SEARCH (FKEQ | FKGE | GKEQ | GKGE) \
         | VERSION <operand>)*",
    ),
    (
        K::CollectStmt,
        "COLLECT <expr> INTO <target> (ASSIGNING <target> [CASTING] | REFERENCE INTO <target>)*",
    ),
    (K::SortStmt, "SORT <sort_body>"),
    (
        K::DescribeStmt,
        "DESCRIBE (FIELD <operand> (TYPE <target> [COMPONENTS <target>] | LENGTH <target> \
         IN (CHARACTER | BYTE) MODE | DECIMALS <target> | OUTPUT-LENGTH <target> | HELP-ID <target> \
         | EDIT MASK <target> | INTO <target>)+ | TABLE <operand> (KIND <target> | LINES <target> \
         | OCCURS <target>)* | DISTANCE BETWEEN <operand> AND <operand> INTO <target> \
         IN (CHARACTER | BYTE) MODE | LIST (NUMBER OF (LINES | PAGES) <target> | LINE <expr> PAGE <target> \
         | PAGE <expr> <any>*) <any>*)",
    ),
    (K::SumStmt, "SUM"),
    (K::SummingStmt, "SUMMING <operand>"),
    (K::ExtractStmt, "EXTRACT <id>"),
    (
        K::InsertFieldGroupStmt,
        "INSERT (!(INTO | USING | STEP | FROM | LINES) <operand>)+ INTO <id>",
    ),
    // ---- open sql ------------------------------------------------------
    (K::SelectStmt, "<sql_select>"),
    (
        K::WithStmt,
        "WITH (<sql_cte> (',' <sql_cte>)* <sql_select> | <dyn> <sql_clause>*)",
    ),
    (
        K::InsertDatabaseStmt,
        "INSERT (INTO <sql_source> (VALUES <sql_target> | FROM (TABLE <sql_target> \
         | '(' <sql_select> ')' | <sql_target>)) \
         | <sql_source> [<sql_client>] FROM (TABLE <sql_target> | '(' <sql_select> ')' | <sql_target>) \
         | <sql_source> [<sql_target>]) \
         (ACCEPTING DUPLICATE KEYS | <sql_client> | OPTIONS | CONNECTION <sql_conn> \
         | MAPPING FROM ENTITY)*",
    ),
    (
        K::UpdateDatabaseStmt,
        "UPDATE <sql_source> (SET <sql_set> | FROM (TABLE <sql_target> | <sql_target>) \
         | WHERE <sql_cond> | <sql_client> | OPTIONS | CONNECTION <sql_conn> \
         | <sql_indicators> | INDICATORS (SET | NOT SET) STRUCTURE <id> | MAPPING FROM ENTITY)*",
    ),
    (
        K::ModifyDatabaseStmt,
        "MODIFY <sql_source> (FROM (TABLE <sql_target> | '(' <sql_select> ')' | <sql_target>) \
         | <sql_client> | OPTIONS | CONNECTION <sql_conn> | MAPPING FROM ENTITY)*",
    ),
    (
        K::DeleteDatabaseStmt,
        "DELETE (FROM <sql_source> | <sql_source>) (WHERE <sql_cond> | FROM (TABLE <sql_target> \
         | <sql_target>) | <sql_client> | OPTIONS | CONNECTION <sql_conn> \
         | ORDER BY <any>+ | OFFSET <sql_expr> | UP TO <sql_expr> ROWS | MAPPING FROM ENTITY \
         | VERSION <operand>)*",
    ),
    (
        K::OpenCursorStmt,
        "OPEN CURSOR [WITH HOLD] <sql_target> FOR (<sql_select> | WITH <sql_cte> (',' <sql_cte>)* <sql_select> \
         | <dyn> <sql_clause>*)",
    ),
    (
        K::FetchStmt,
        "FETCH NEXT CURSOR <sql_expr> (<sql_into> | PACKAGE SIZE <sql_expr> | EXTENDED RESULT <operand>)*",
    ),
    (K::CloseCursorStmt, "CLOSE CURSOR <sql_expr>"),
    (K::CommitWorkStmt, "COMMIT WORK [AND WAIT]"),
    (K::CommitConnectionStmt, "COMMIT CONNECTION (<dyn> | <id>)"),
    (K::RollbackWorkStmt, "ROLLBACK WORK"),
    (
        K::RollbackConnectionStmt,
        "ROLLBACK CONNECTION (<dyn> | <id>)",
    ),
    // ---- rap / eml -----------------------------------------------------
    (
        K::ReadEntitiesStmt,
        "READ (ENTITIES OPERATIONS <operand> | ENTITY [IN LOCAL MODE | <eml_priv>] <type> <eml_op>+ \
         | ENTITIES OF <type> [IN LOCAL MODE | <eml_priv>] (ENTITY <type> <eml_op>+)+) \
         (<eml_response> | <eml_op>)*",
    ),
    (
        K::ModifyEntitiesStmt,
        "MODIFY (ENTITIES OPERATIONS <operand> | ENTITY [IN LOCAL MODE | <eml_priv>] <type> <eml_op>+ \
         | ENTITIES OF <type> [IN LOCAL MODE | <eml_priv>] (ENTITY <type> <eml_op>+)+ | AUGMENTING ENTITY <type> \
         <eml_op>+ | AUGMENTING ENTITIES OF <type> (ENTITY <type> <eml_op>+)+) \
         (<eml_response> | <eml_op>)*",
    ),
    (
        K::CommitEntitiesStmt,
        "COMMIT ENTITIES END \
         | COMMIT ENTITIES [BEGIN] [IN SIMULATION MODE] [BEGIN] \
         (RESPONSE OF <type> <eml_response>+ | RESPONSES [OF <operand>] \
         | (FAILED | REPORTED) <target>)*",
    ),
    (K::RollbackEntitiesStmt, "ROLLBACK ENTITIES"),
    // ---- messages and lists --------------------------------------------
    (
        K::MessageStmt,
        "MESSAGE <message_spec> (DISPLAY LIKE <expr> | RAISING <id> | INTO <target> \
         | WITH (!(INTO | RAISING | DISPLAY) <expr>)+)*",
    ),
    (
        K::WriteStmt,
        "WRITE [<write_pos>] [!TO <expr> [<len>]] (<write_opt> | TO <target> | <write_pos>)*",
    ),
    (K::UlineStmt, "ULINE [<write_pos>] [NO-GAP]"),
    (K::SkipStmt, "SKIP [TO LINE <expr> | <expr>]"),
    (K::NewLineStmt, "NEW-LINE [NO-SCROLLING | SCROLLING]"),
    (
        K::NewPageStmt,
        "NEW-PAGE (NO-TITLE | WITH-TITLE | NO-HEADING | WITH-HEADING | NO DIALOG \
         | LINE-SIZE <expr> | LINE-COUNT <expr> | PRINT (ON | OFF) | PARAMETERS <operand> \
         | ARCHIVE PARAMETERS <operand> | NEW-SECTION | NO-TOPOFPAGE | SPOOL PARAMETERS <operand> \
         | KEEP IN SPOOL <expr> | IMMEDIATELY <expr> | DESTINATION <expr> | COPIES <expr> \
         | LIST NAME <expr> | LIST DATASET <expr> | COVER TEXT <expr> | LIST AUTHORITY <expr> \
         | SAP COVER PAGE <expr> | RECEIVER <expr> | DEPARTMENT <expr> | LAYOUT <expr>)*",
    ),
    (K::FormatStmt, "FORMAT (<write_opt> | ON | OFF)*"),
    (K::PositionStmt, "POSITION <expr>"),
    (K::BackStmt, "BACK"),
    (K::ReserveStmt, "RESERVE <expr> LINES"),
    (K::HideStmt, "HIDE <operand>"),
    (K::ScrollStmt, "SCROLL LIST <any>*"),
    (
        K::WindowStmt,
        "WINDOW STARTING AT <expr> <expr> [ENDING AT <expr> <expr>]",
    ),
    (K::PrintControlStmt, "PRINT-CONTROL <any>+"),
    (K::SummaryStmt, "SUMMARY"),
    (K::DetailStmt, "DETAIL"),
    (K::ReadLineStmt, "READ (LINE <expr> | CURRENT LINE) <any>*"),
    (K::SuppressDialogStmt, "SUPPRESS DIALOG"),
    // ---- files, memory, misc -------------------------------------------
    (
        K::OpenDatasetStmt,
        "OPEN DATASET <expr> (FOR (INPUT | OUTPUT | APPENDING | UPDATE) | IN (BINARY MODE \
         | TEXT MODE | LEGACY TEXT MODE | LEGACY BINARY MODE) | ENCODING (DEFAULT | UTF-8 | NON-UNICODE) \
         | SKIPPING BYTE-ORDER MARK | WITH BYTE-ORDER MARK | WITH (SMART | NATIVE | UNIX | WINDOWS) \
         LINEFEED | AT POSITION <expr> | TYPE <expr> | MESSAGE <target> | FILTER <expr> \
         | IGNORING CONVERSION ERRORS | REPLACEMENT CHARACTER <expr> | CODE PAGE <expr> \
         | (BIG | LITTLE) ENDIAN)*",
    ),
    (K::CloseDatasetStmt, "CLOSE DATASET <expr>"),
    (K::DeleteDatasetStmt, "DELETE DATASET <expr>"),
    (
        K::TransferStmt,
        "TRANSFER <expr> TO <expr> [LENGTH <expr>] [NO END OF LINE]",
    ),
    (
        K::ReadDatasetStmt,
        "READ DATASET <expr> INTO <target> [MAXIMUM LENGTH <expr>] [ACTUAL LENGTH <target>] [LENGTH <target>]",
    ),
    (
        K::TruncateDatasetStmt,
        "TRUNCATE DATASET <expr> AT (CURRENT POSITION | POSITION <expr>)",
    ),
    (
        K::ExportStmt,
        "EXPORT (<id> (FROM | '=') <expr> | <dyn> | (!(TO | FROM) <operand>))+ TO <export_medium> \
         (COMPRESSION (ON | OFF) | FROM <operand> | CLIENT <expr> | ID <expr> \
         | USING <id> [^'(' ^<id> ^')'] | CODE PAGE HINT <expr>)*",
    ),
    (
        K::ImportStmt,
        "IMPORT (<id> (TO | '=') <target> | <dyn> | (!FROM <target>))+ FROM <export_medium> \
         (ACCEPTING PADDING | ACCEPTING TRUNCATION | IGNORING CONVERSION ERRORS \
         | IGNORING STRUCTURE BOUNDARIES | IN CHAR-TO-HEX MODE | TO <target> | CLIENT <expr> \
         | ID <expr> | CODE PAGE INTO <target> | ENDIAN INTO <target> | REPLACEMENT CHARACTER <expr> \
         | USING <id> [^'(' ^<id> ^')'])*",
    ),
    (
        K::ImportDirectoryStmt,
        "IMPORT DIRECTORY INTO <target> FROM DATABASE <operand> [CLIENT <expr>] ID <expr>",
    ),
    (
        K::DeleteMemoryStmt,
        "DELETE FROM (MEMORY ID <expr> | DATABASE <operand> [CLIENT <expr>] ID <expr> \
         | SHARED (MEMORY | BUFFER) <operand> [CLIENT <expr>] ID <expr>)",
    ),
    (
        K::WaitStmt,
        "WAIT (UNTIL <cond> [UP TO <expr> SECONDS] | UP TO <expr> SECONDS | FOR \
         (ASYNCHRONOUS TASKS | MESSAGING CHANNELS | PUSH CHANNELS) UNTIL <cond> [UP TO <expr> SECONDS])",
    ),
    (
        K::AuthorityCheckStmt,
        "AUTHORITY-CHECK OBJECT <expr> [FOR USER <expr>] (ID <expr> (FIELD <expr> | DUMMY))+",
    ),
    (
        K::AuthorityCheckDisableStmt,
        "AUTHORITY-CHECK DISABLE (BEGIN CONTEXT <type> [^'~' ^<id>] | END)",
    ),
    (
        K::GenerateSubroutinePoolStmt,
        "GENERATE SUBROUTINE POOL <expr> NAME <target> (MESSAGE <target> | INCLUDE <target> \
         | LINE <target> | WORD <target> | OFFSET <target> | MESSAGE-ID <target> | SHORTDUMP-ID <target>)*",
    ),
    (K::GenerateReportStmt, "GENERATE REPORT <expr> <any>*"),
    (K::SyntaxCheckStmt, "SYNTAX-CHECK FOR <operand> <any>+"),
    (K::ScanStmt, "SCAN ABAP-SOURCE <any>+"),
    (
        K::InsertReportStmt,
        "INSERT REPORT <expr> FROM <operand> (STATE <expr> | EXTENSION TYPE <expr> \
         | DIRECTORY ENTRY <operand> | UNICODE ENABLING <expr> | PROGRAM TYPE <expr> \
         | FIXED-POINT ARITHMETIC <expr> | VERSION <expr> | KEEPING DIRECTORY ENTRY)*",
    ),
    (
        K::ReadReportStmt,
        "READ REPORT <expr> INTO <target> [STATE <expr>] [MAXIMUM WIDTH INTO <target>]",
    ),
    (K::DeleteReportStmt, "DELETE REPORT <expr> [STATE <expr>]"),
    (
        K::InsertTextpoolStmt,
        "INSERT TEXTPOOL <expr> FROM <operand> LANGUAGE <expr> [STATE <expr>]",
    ),
    (
        K::ReadTextpoolStmt,
        "READ TEXTPOOL <expr> (INTO <target> | LANGUAGE <expr> | STATE <expr>)+",
    ),
    (
        K::DeleteTextpoolStmt,
        "DELETE TEXTPOOL <expr> [LANGUAGE <expr>] [STATE <expr>]",
    ),
    (K::EditorCallStmt, "EDITOR-CALL FOR <any>+"),
    (K::SystemCallStmt, "SYSTEM-CALL <any>+"),
    (
        K::ReceiveStmt,
        "RECEIVE RESULTS FROM FUNCTION <expr> (KEEPING TASK | IMPORTING <fm_params> \
         | TABLES <fm_params> | CHANGING <fm_params> | EXCEPTIONS <fm_exc>+)*",
    ),
    (K::CommunicationStmt, "COMMUNICATION <any>+"),
    (K::MaximumStmt, "(MAXIMUM | MINIMUM) <operand>"),
    (K::DemandStmt, "DEMAND <any>+"),
    (K::SupplyStmt, "SUPPLY <any>+"),
    (K::ContextsStmt, "CONTEXTS <id>"),
    (K::FieldsStmt, "FIELDS <operand>"),
    // ---- statements without a leading keyword --------------------------
    (
        K::AssignmentStmt,
        "<target> ('=' (<target> '=')* | '?=' | '+=' | '-=' | '*=' | '/=' | '&&=') <expr>",
    ),
    (K::CallStmt, "<operand>"),
];

/// Statement-like rules used by the grammars above, defined after the
/// statement table because they refer to statement-specific pieces.
pub(crate) const MORE_RULES: &[(&str, Option<K>, &str)] = &[
    (
        "form_param",
        Some(K::Parameter),
        "!(TABLES | USING | CHANGING | RAISING) (VALUE <paren_id> | <id>) \
         [STRUCTURE <type> | <typing>]",
    ),
    (
        "loop_add",
        None,
        "INTO <target> | ASSIGNING <target> [CASTING] | REFERENCE INTO <target> \
         | TRANSPORTING NO FIELDS | FROM <expr> | TO <expr> | WHERE <cond> | USING KEY <key_name> \
         | STEP <expr> | GROUP BY <group_key> [ASCENDING | DESCENDING] [AS TEXT] \
         [WITHOUT MEMBERS] [INTO <target> | ASSIGNING <target> | REFERENCE INTO <target>] \
         | CASTING",
    ),
    (
        "group_key",
        None,
        "'(' (<id> '=' GROUP (SIZE | INDEX) | <id> '=' <expr> | GROUP SIZE | GROUP INDEX)+ ')' | <expr>",
    ),
    ("key_name", None, "<dyn> | <operand>"),
    (
        "read_key",
        None,
        "WITH TABLE KEY [<key_name> COMPONENTS] (<read_comp> '=' <expr>)+ \
         | WITH KEY <key_name> COMPONENTS (<read_comp> '=' <expr>)+ \
         | WITH KEY (<read_comp> '=' <expr>)+ [BINARY SEARCH] \
         | WITH KEY ['='] <expr> [BINARY SEARCH] \
         | WHERE (<dyn> | <cond>) \
         | INDEX <expr> [USING KEY <key_name>] \
         | FROM <expr> [USING KEY <key_name>] \
         | USING KEY <key_name>",
    ),
    ("read_comp", None, "<dyn> | <operand>"),
    (
        "sort_body",
        None,
        "<target> (STABLE | ASCENDING | DESCENDING | AS TEXT | BY <sort_item>+)* \
         | (STABLE | ASCENDING | DESCENDING | AS TEXT | BY <sort_item>+)*",
    ),
    (
        "sort_item",
        None,
        "!(STABLE | ASCENDING | DESCENDING | AS) (<dyn> | <operand>) (ASCENDING | DESCENDING | AS TEXT)*",
    ),
    (
        "replace_find",
        None,
        "[FIRST (OCCURRENCE | OCCURENCE) OF | ALL (OCCURRENCES | OCCURENCES) OF] [SUBSTRING | REGEX | PCRE] !SECTION <expr>",
    ),
    ("section", None, "(OFFSET <expr> | LENGTH <expr>)+"),
    (
        "replace_opt",
        None,
        "WITH <expr> | VERBATIM | IN (CHARACTER | BYTE) MODE | (RESPECTING | IGNORING) CASE \
         | REPLACEMENT COUNT <target> | REPLACEMENT OFFSET <target> | REPLACEMENT LENGTH <target> \
         | REPLACEMENT LINE <target> | RESULTS <target> | LENGTH <expr> | INTO <target> \
         | FROM <expr> [OFFSET <expr>] | TO <expr> [OFFSET <expr>]",
    ),
    (
        "find_opt",
        None,
        "IN (CHARACTER | BYTE) MODE | (RESPECTING | IGNORING) CASE | MATCH COUNT <target> \
         | MATCH OFFSET <target> | MATCH LENGTH <target> | MATCH LINE <target> \
         | RESULTS <target> | SUBMATCHES (!(MATCH | RESULTS | IN | RESPECTING | IGNORING) <target>)+ \
         | FROM <expr> [OFFSET <expr>] | TO <expr> [OFFSET <expr>]",
    ),
    (
        "assign_source",
        None,
        "COMPONENT <expr> OF STRUCTURE <operand> | TABLE FIELD <dyn> \
         | LOCAL COPY OF [INITIAL] [LINE OF] <operand> | <operand> INCREMENT <expr> \
         | <expr> | <dyn>",
    ),
    (
        "type_spec_dyn",
        None,
        "REF TO <dyn> | LINE OF <dyn> | [<table_kind>] TABLE OF [REF TO] <dyn> <table_key>* \
         | <type_spec>",
    ),
    (
        "fm_params",
        None,
        "(!(EXPORTING | IMPORTING | TABLES | CHANGING | EXCEPTIONS) <fm_param>)+",
    ),
    ("fm_param", Some(K::NamedArg), "<id> '=' <expr>"),
    (
        "fm_exc",
        Some(K::NamedArg),
        "(<id> | OTHERS) ['=' <expr> [MESSAGE <target>]] | <expr>",
    ),
    (
        "message_spec",
        Some(K::MessageSpec),
        "ID <expr> [TYPE <expr>] NUMBER <expr> | <msg_short> | OID <expr> TYPE <expr> \
         | <expr> TYPE <expr> | <expr>",
    ),
    (
        "msg_short",
        None,
        "<id> ^'(' ^<any> ^')' | <id> ^'(' ^<any> ^'-' ^<any> ^')'",
    ),
    (
        "export_medium",
        Some(K::ExportMedium),
        "MEMORY ID <expr> | DATABASE <operand> [ID <expr>] | SHARED (MEMORY | BUFFER) <operand> [ID <expr>] \
         | DATA BUFFER <target> | INTERNAL TABLE <target> | <dyn> | DATASET <expr> | LOGFILE ID <expr>",
    ),
    (
        "comp_op",
        None,
        "'=' | '<>' | '><' | '<' | '>' | '<=' | '>=' | '=<' | '=>' | EQ | NE | LT | GT | LE | GE \
         | CP | NP | CS | NS | CA | NA | CO | CN",
    ),
];

/// Statement grammars of dynpro flow logic (`*.screen_NNNN.abap`).
pub(crate) const FLOW_STATEMENTS: &[(K, &str)] = &[
    (
        K::ProcessStmt,
        "PROCESS (BEFORE OUTPUT | AFTER INPUT | ON HELP-REQUEST | ON VALUE-REQUEST)",
    ),
    (
        K::FlowModuleStmt,
        "MODULE <id> [AT EXIT-COMMAND | AT CURSOR-SELECTION | ON INPUT | ON REQUEST \
         | ON CHAIN-INPUT | ON CHAIN-REQUEST | ON '*-INPUT' | SWITCH <id>]",
    ),
    (
        K::FieldStmt,
        "FIELD (!(MODULE | WITH | VALUES | SELECT) <operand>)+ (MODULE <id> [ON (INPUT | REQUEST \
         | CHAIN-INPUT | CHAIN-REQUEST | '*-INPUT')] | WITH <operand> | VALUES <any>+ \
         | SELECT <any>+)*",
    ),
    (K::FlowChainStmt, "CHAIN"),
    (K::EndChainStmt, "ENDCHAIN"),
    (
        K::FlowLoopStmt,
        "LOOP (AT <operand> | INTO <operand> | WITH CONTROL <id> | CURSOR <operand>)*",
    ),
    (K::EndLoopStmt, "ENDLOOP"),
    (
        K::CallSubscreenStmt,
        "CALL SUBSCREEN <id> [INCLUDING <expr> <expr>]",
    ),
];
