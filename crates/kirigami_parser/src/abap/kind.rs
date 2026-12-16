//! Kinds of the ABAP syntax tree: tokens, structure nodes, expression nodes
//! and one kind per statement.

use rowan::Language;

macro_rules! kinds {
    (
        tokens { $($(#[$tok_m:meta])* $tok:ident,)* }
        structure { $($(#[$st_m:meta])* $st:ident,)* }
        blocks { $($(#[$blk_m:meta])* $blk:ident,)* }
        clauses { $($(#[$cl_m:meta])* $cl:ident,)* }
        nodes { $($(#[$node_m:meta])* $node:ident,)* }
        statements { $($(#[$stmt_m:meta])* $stmt:ident,)* }
    ) => {
        /// The kind of a token or node in the ABAP syntax tree.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u16)]
        pub enum SyntaxKind {
            $($(#[$tok_m])* $tok,)* $($(#[$st_m])* $st,)* $($(#[$blk_m])* $blk,)*
            $($(#[$cl_m])* $cl,)* $($(#[$node_m])* $node,)* $($(#[$stmt_m])* $stmt,)*
        }

        impl SyntaxKind {
            /// All kinds, in the order of their raw values.
            pub const ALL: &'static [SyntaxKind] = &[
                $(SyntaxKind::$tok,)* $(SyntaxKind::$st,)* $(SyntaxKind::$blk,)*
                $(SyntaxKind::$cl,)* $(SyntaxKind::$node,)* $(SyntaxKind::$stmt,)*
            ];
            const TOKENS: &'static [SyntaxKind] = &[$(SyntaxKind::$tok,)*];
            const BLOCKS: &'static [SyntaxKind] = &[$(SyntaxKind::$blk,)*];
            const CLAUSES: &'static [SyntaxKind] = &[$(SyntaxKind::$cl,)*];
            const STATEMENTS: &'static [SyntaxKind] = &[$(SyntaxKind::$stmt,)*];
        }
    };
}

kinds! {
    tokens {
        Whitespace,
        Newline,
        StarComment,
        QuoteComment,
        DocComment,
        PseudoComment,
        Pragma,
        Opaque,
        Keyword,
        Ident,
        Number,
        CharLiteral,
        StringLiteral,
        TemplateFull,
        TemplateHead,
        TemplateMiddle,
        TemplateTail,
        Period,
        Comma,
        Colon,
        LParen,
        RParen,
        LBracket,
        RBracket,
        LBrace,
        RBrace,
        At,
        Selector,
        Dash,
        Operator,
        Word,
    }
    structure {
        SourceFile,
        /// Tokens the parser could not place.
        Error,
        /// A chained statement `A: b, c.`: a [`SyntaxKind::ChainHead`], the
        /// colon, and one statement node per part, separated by commas.
        ChainStmt,
        /// The shared beginning of a chained statement, before the colon.
        ChainHead,
        /// The statements between the opening statement of a block or clause
        /// and the next statement of the same block.
        Body,
    }
    blocks {
        ClassDefinitionBlock,
        ClassImplementationBlock,
        InterfaceBlock,
        MethodBlock,
        FormBlock,
        FunctionBlock,
        ModuleBlock,
        IfBlock,
        CaseBlock,
        DoBlock,
        WhileBlock,
        LoopBlock,
        TryBlock,
        CatchSystemExceptionsBlock,
        AtBlock,
        OnChangeBlock,
        ProvideBlock,
        SelectBlock,
        WithBlock,
        ExecSqlBlock,
        TestSeamBlock,
        TestInjectionBlock,
        EnhancementSectionBlock,
        EnhancementBlock,
        DefineBlock,
        FlowChainBlock,
    }
    clauses {
        SectionClause,
        ElseIfClause,
        ElseClause,
        WhenClause,
        CatchClause,
        CleanupClause,
    }
    nodes {
        Name,
        TypeName,
        TypeSpec,
        TableKey,
        Declaration,
        Parameter,
        ArgList,
        NamedArg,
        ParamGroup,
        PathExpr,
        TableExpr,
        ConstructorExpr,
        RowExpr,
        TemplateExpr,
        TemplateEmbed,
        BinaryExpr,
        UnaryExpr,
        ParenExpr,
        Literal,
        InlineDecl,
        OffsetLength,
        Dynamic,
        LogicalExpr,
        NotExpr,
        ComparisonExpr,
        MessageSpec,
        ExportMedium,
        EmlEntity,
        SqlSelect,
        SqlFieldList,
        SqlField,
        SqlInto,
        SqlOrderBy,
        SqlCte,
        SqlSource,
        SqlJoin,
        SqlHost,
        SqlCase,
        SqlCast,
        SqlFunc,
    }
    statements {
        /// A statement whose first word matches no statement grammar.
        UnknownStmt,
        /// A call of a macro defined in the same source.
        MacroCallStmt,
        /// A period without a statement before it.
        EmptyStmt,
        ProcessStmt,
        FlowModuleStmt,
        FieldStmt,
        FlowChainStmt,
        EndChainStmt,
        FlowLoopStmt,
        CallSubscreenStmt,
        ReportStmt,
        ProgramStmt,
        FunctionPoolStmt,
        ClassPoolStmt,
        InterfacePoolStmt,
        TypePoolStmt,
        TypePoolsStmt,
        IncludeTypeStmt,
        IncludeStmt,
        DataStmt,
        ClassDataStmt,
        StaticsStmt,
        ConstantsStmt,
        TypesStmt,
        LocalStmt,
        FieldSymbolStmt,
        TablesStmt,
        NodesStmt,
        RangesStmt,
        FieldGroupsStmt,
        InfotypesStmt,
        ControlsStmt,
        ParametersStmt,
        SelectOptionsStmt,
        SelectionScreenStmt,
        ClassDeferredStmt,
        ClassDefinitionStmt,
        ClassLocalFriendsStmt,
        ClassImplementationStmt,
        EndClassStmt,
        InterfaceDeferredStmt,
        InterfaceStmt,
        EndInterfaceStmt,
        PublicSectionStmt,
        ProtectedSectionStmt,
        PrivateSectionStmt,
        InterfacesStmt,
        AliasesStmt,
        MethodsStmt,
        ClassMethodsStmt,
        EventsStmt,
        ClassEventsStmt,
        MethodStmt,
        EndMethodStmt,
        FormStmt,
        /// `FORM … DEFINITION`, an obsolete declaration without a body.
        FormDefinitionStmt,
        EndFormStmt,
        FunctionStmt,
        EndFunctionStmt,
        ModuleStmt,
        EndModuleStmt,
        PerformStmt,
        DefineStmt,
        EndOfDefinitionStmt,
        LoadOfProgramStmt,
        InitializationStmt,
        StartOfSelectionStmt,
        EndOfSelectionStmt,
        AtSelectionScreenStmt,
        AtLineSelectionStmt,
        AtUserCommandStmt,
        TopOfPageStmt,
        EndOfPageStmt,
        IfStmt,
        ElseIfStmt,
        ElseStmt,
        EndIfStmt,
        CaseTypeStmt,
        CaseStmt,
        WhenTypeStmt,
        WhenOthersStmt,
        WhenStmt,
        EndCaseStmt,
        DoStmt,
        EndDoStmt,
        WhileStmt,
        EndWhileStmt,
        LoopAtScreenStmt,
        LoopStmt,
        EndLoopStmt,
        TryStmt,
        CatchStmt,
        CleanupStmt,
        EndTryStmt,
        CatchSystemExceptionsStmt,
        EndCatchStmt,
        AtStmt,
        EndAtStmt,
        OnChangeStmt,
        EndOnStmt,
        ProvideStmt,
        EndProvideStmt,
        EndSelectStmt,
        EndWithStmt,
        ExecSqlStmt,
        EndExecStmt,
        TestSeamStmt,
        EndTestSeamStmt,
        TestInjectionStmt,
        EndTestInjectionStmt,
        EnhancementPointStmt,
        EnhancementSectionStmt,
        EndEnhancementSectionStmt,
        EnhancementStmt,
        EndEnhancementStmt,
        EnhancementOptionsStmt,
        ReturnStmt,
        ExitStmt,
        CheckStmt,
        ContinueStmt,
        StopStmt,
        RejectStmt,
        ResumeStmt,
        RetryStmt,
        LeaveStmt,
        RaiseExceptionStmt,
        RaiseEntityEventStmt,
        RaiseEventStmt,
        RaiseStmt,
        BreakPointStmt,
        BreakStmt,
        LogPointStmt,
        AssertStmt,
        CallDatabaseProcedureStmt,
        CallMethodStmt,
        CallMethodOleStmt,
        CallFunctionStmt,
        CallTransactionStmt,
        CallScreenStmt,
        CallSelectionScreenStmt,
        CallTransformationStmt,
        CallBadiStmt,
        CallKernelStmt,
        CallDialogStmt,
        CallCustomerFunctionStmt,
        SubmitStmt,
        SetHandlerStmt,
        SetScreenStmt,
        SetPfStatusStmt,
        SetTitlebarStmt,
        SetCursorStmt,
        SetParameterStmt,
        GetParameterStmt,
        SetBitStmt,
        GetBitStmt,
        SetCountryStmt,
        SetLocaleStmt,
        GetLocaleStmt,
        SetLanguageStmt,
        SetUpdateTaskStmt,
        SetBlankLinesStmt,
        SetExtendedCheckStmt,
        SetRunTimeStmt,
        GetRunTimeStmt,
        SetMarginStmt,
        SetLeftScrollStmt,
        SetUserCommandStmt,
        SetHoldDataStmt,
        SetDatasetStmt,
        GetDatasetStmt,
        SetPropertyStmt,
        GetPropertyStmt,
        FreeObjectStmt,
        GetTimeStmt,
        GetReferenceStmt,
        GetBadiStmt,
        GetCursorStmt,
        GetPfStatusStmt,
        GetPermissionsStmt,
        SetLocksStmt,
        GetNodeStmt,
        PutStmt,
        SetAssociationStmt,
        SetFlagsStmt,
        MoveStmt,
        MoveCorrespondingStmt,
        ComputeStmt,
        ClearStmt,
        FreeMemoryStmt,
        FreeStmt,
        RefreshControlStmt,
        RefreshStmt,
        AddCorrespondingStmt,
        AddStmt,
        SubtractStmt,
        MultiplyStmt,
        DivideStmt,
        ConcatenateStmt,
        CondenseStmt,
        SplitStmt,
        ReplaceStmt,
        FindStmt,
        SearchStmt,
        ShiftStmt,
        TranslateStmt,
        OverlayStmt,
        UnpackStmt,
        PackStmt,
        ConvertStmt,
        AssignStmt,
        UnassignStmt,
        CreateObjectStmt,
        CreateDataStmt,
        AppendStmt,
        InsertInternalStmt,
        ModifyInternalStmt,
        ModifyLineStmt,
        ModifyScreenStmt,
        DeleteInternalStmt,
        ReadTableStmt,
        CollectStmt,
        SortStmt,
        DescribeStmt,
        SumStmt,
        SummingStmt,
        ExtractStmt,
        InsertFieldGroupStmt,
        SelectStmt,
        WithStmt,
        InsertDatabaseStmt,
        UpdateDatabaseStmt,
        ModifyDatabaseStmt,
        DeleteDatabaseStmt,
        OpenCursorStmt,
        FetchStmt,
        CloseCursorStmt,
        CommitWorkStmt,
        CommitConnectionStmt,
        RollbackWorkStmt,
        RollbackConnectionStmt,
        ReadEntitiesStmt,
        ModifyEntitiesStmt,
        CommitEntitiesStmt,
        RollbackEntitiesStmt,
        MessageStmt,
        WriteStmt,
        UlineStmt,
        SkipStmt,
        NewLineStmt,
        NewPageStmt,
        FormatStmt,
        PositionStmt,
        BackStmt,
        ReserveStmt,
        HideStmt,
        ScrollStmt,
        WindowStmt,
        PrintControlStmt,
        SummaryStmt,
        DetailStmt,
        ReadLineStmt,
        SuppressDialogStmt,
        OpenDatasetStmt,
        CloseDatasetStmt,
        DeleteDatasetStmt,
        TransferStmt,
        ReadDatasetStmt,
        TruncateDatasetStmt,
        ExportStmt,
        ImportStmt,
        ImportDirectoryStmt,
        DeleteMemoryStmt,
        WaitStmt,
        AuthorityCheckStmt,
        AuthorityCheckDisableStmt,
        GenerateSubroutinePoolStmt,
        GenerateReportStmt,
        SyntaxCheckStmt,
        ScanStmt,
        InsertReportStmt,
        ReadReportStmt,
        DeleteReportStmt,
        InsertTextpoolStmt,
        ReadTextpoolStmt,
        DeleteTextpoolStmt,
        EditorCallStmt,
        SystemCallStmt,
        ReceiveStmt,
        CommunicationStmt,
        MaximumStmt,
        DemandStmt,
        SupplyStmt,
        ContextsStmt,
        FieldsStmt,
        AssignmentStmt,
        CallStmt,
        GenerateDynproStmt,
        DeleteDynproStmt,
        ExportDynproStmt,
        ImportDynproStmt,
    }
}

impl SyntaxKind {
    /// The kind with the raw value `raw`, if there is one.
    pub fn from_raw(raw: u16) -> Option<SyntaxKind> {
        SyntaxKind::ALL.get(raw as usize).copied()
    }

    pub fn is_token(self) -> bool {
        self <= *SyntaxKind::TOKENS.last().unwrap_or(&SyntaxKind::Word)
    }

    /// Whitespace, line breaks and comments.
    pub fn is_trivia(self) -> bool {
        self <= SyntaxKind::PseudoComment
    }

    pub fn is_comment(self) -> bool {
        matches!(
            self,
            SyntaxKind::StarComment
                | SyntaxKind::QuoteComment
                | SyntaxKind::DocComment
                | SyntaxKind::PseudoComment
        )
    }

    /// A statement node (not a [`SyntaxKind::ChainStmt`]).
    pub fn is_statement(self) -> bool {
        self >= SyntaxKind::STATEMENTS[0]
    }

    /// A block node such as [`SyntaxKind::IfBlock`].
    pub fn is_block(self) -> bool {
        // the kinds of a group are contiguous
        self >= SyntaxKind::BLOCKS[0] && self <= SyntaxKind::BLOCKS[SyntaxKind::BLOCKS.len() - 1]
    }

    /// A clause of a block such as [`SyntaxKind::ElseClause`].
    pub fn is_clause(self) -> bool {
        self >= SyntaxKind::CLAUSES[0] && self <= SyntaxKind::CLAUSES[SyntaxKind::CLAUSES.len() - 1]
    }

    /// The name of the kind, as in the source (`IfStmt`).
    pub fn name(self) -> String {
        format!("{self:?}")
    }
}

impl From<SyntaxKind> for rowan::SyntaxKind {
    fn from(kind: SyntaxKind) -> rowan::SyntaxKind {
        rowan::SyntaxKind(kind as u16)
    }
}

/// The ABAP language for [`rowan`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Abap {}

impl Language for Abap {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> SyntaxKind {
        SyntaxKind::from_raw(raw.0).unwrap_or(SyntaxKind::Error)
    }

    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type SyntaxNode = rowan::SyntaxNode<Abap>;
pub type SyntaxToken = rowan::SyntaxToken<Abap>;
pub type SyntaxElement = rowan::SyntaxElement<Abap>;
