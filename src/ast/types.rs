use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════
// Comment types
// ═══════════════════════════════════════════════════════════════════════

/// The type of a SQL comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CommentType {
    /// Single-line comment starting with `--`
    Line,
    /// Block comment delimited by `/* ... */`
    Block,
    /// MySQL-style hash comment starting with `#`
    Hash,
}

// ═══════════════════════════════════════════════════════════════════════
// Identifier quoting style
// ═══════════════════════════════════════════════════════════════════════

/// How an identifier (column, table, alias) was quoted in the source SQL.
///
/// Used to preserve and transform quoting across dialects (e.g. backtick
/// for MySQL/BigQuery → double-quote for PostgreSQL → bracket for T-SQL).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum QuoteStyle {
    /// Bare / unquoted identifier
    #[default]
    None,
    /// `"identifier"` — ANSI SQL, PostgreSQL, Oracle, Snowflake, etc.
    DoubleQuote,
    /// `` `identifier` `` — MySQL, BigQuery, Hive, Spark, etc.
    Backtick,
    /// `[identifier]` — T-SQL / SQL Server
    Bracket,
}

impl QuoteStyle {
    /// Returns the canonical quoting style for the given dialect.
    #[must_use]
    pub fn for_dialect(dialect: crate::dialects::Dialect) -> Self {
        use crate::dialects::Dialect;
        match dialect {
            Dialect::Tsql | Dialect::Fabric => QuoteStyle::Bracket,
            Dialect::Mysql
            | Dialect::BigQuery
            | Dialect::Hive
            | Dialect::Spark
            | Dialect::Databricks
            | Dialect::Doris
            | Dialect::SingleStore
            | Dialect::StarRocks => QuoteStyle::Backtick,
            // ANSI, Postgres, Oracle, Snowflake, Presto, Trino, etc.
            _ => QuoteStyle::DoubleQuote,
        }
    }

    /// Returns `true` when the identifier carries explicit quoting.
    #[must_use]
    pub fn is_quoted(self) -> bool {
        !matches!(self, QuoteStyle::None)
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Top-level statement types
// ═══════════════════════════════════════════════════════════════════════

/// A fully parsed SQL statement.
///
/// Corresponds to the top-level node in sqlglot's expression tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(
    clippy::large_enum_variant,
    reason = "Keep the public AST variant payloads source compatible; boxing is a separate API redesign"
)]
pub enum Statement {
    Select(SelectStatement),
    Insert(InsertStatement),
    Update(UpdateStatement),
    Delete(DeleteStatement),
    CreateTable(CreateTableStatement),
    DropTable(DropTableStatement),
    /// UNION / INTERSECT / EXCEPT between queries
    SetOperation(SetOperationStatement),
    /// ALTER TABLE ...
    AlterTable(AlterTableStatement),
    /// CREATE VIEW ...
    CreateView(CreateViewStatement),
    /// DROP VIEW ...
    DropView(DropViewStatement),
    /// TRUNCATE TABLE ...
    Truncate(TruncateStatement),
    /// BEGIN / COMMIT / ROLLBACK
    Transaction(TransactionStatement),
    /// `EXPLAIN <statement>`
    Explain(ExplainStatement),
    /// USE database
    Use(UseStatement),
    /// MERGE INTO ... USING ... WHEN MATCHED / WHEN NOT MATCHED
    Merge(MergeStatement),
    /// Raw / passthrough expression (for expressions that don't fit a specific statement type)
    Expression(Expr),
    /// Catch-all for statements that the parser accepts for round-tripping
    /// but does not model in detail (e.g. `SET extra_float_digits = 0`,
    /// `SHOW VARIABLES LIKE 'innodb%'`, `GO`, `DECLARE @x INT = 1`,
    /// `COMMENT ON COLUMN t.c IS 'x'`, `CREATE OPERATOR FAMILY …`,
    /// vendor-specific `ALTER TABLE … COMPACT 'major'`).
    ///
    /// The verb (`kind`) preserves the original keyword(s) so the generator
    /// can emit a literal round-trip; `body` is the raw rest of the
    /// statement up to the terminating semicolon/EOF.
    Command(CommandStatement),
}

// ═══════════════════════════════════════════════════════════════════════
// SELECT
// ═══════════════════════════════════════════════════════════════════════

/// A SELECT statement, including CTEs.
///
/// Aligned with sqlglot's `Select` expression which wraps `With`, `From`,
/// `Where`, `Group`, `Having`, `Order`, `Limit`, `Offset`, `Window`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    /// Common Table Expressions (WITH clause)
    pub ctes: Vec<Cte>,
    pub distinct: bool,
    /// TOP N (TSQL-style)
    pub top: Option<Box<Expr>>,
    pub columns: Vec<SelectItem>,
    pub from: Option<FromClause>,
    pub joins: Vec<JoinClause>,
    pub where_clause: Option<Expr>,
    pub group_by: Vec<Expr>,
    pub having: Option<Expr>,
    pub order_by: Vec<OrderByItem>,
    pub limit: Option<Expr>,
    pub offset: Option<Expr>,
    /// Oracle-style FETCH FIRST n ROWS ONLY
    pub fetch_first: Option<Expr>,
    /// QUALIFY clause (BigQuery, Snowflake)
    pub qualify: Option<Expr>,
    /// Named WINDOW definitions
    pub window_definitions: Vec<WindowDefinition>,
    /// T-SQL trailing query hint: the verbatim inner text of a statement-tail
    /// `OPTION ( ... )` clause (e.g. `"MAXRECURSION 200"`). `None` when absent.
    /// Captured opaquely so it survives a `parse -> generate` round-trip; emitted
    /// only for the T-SQL family and dropped for dialects that have no such clause.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_options: Option<String>,
}

/// A Common Table Expression: `name [(col1, col2)] AS [NOT] MATERIALIZED (query)`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cte {
    pub name: String,
    #[serde(default)]
    pub name_quote_style: QuoteStyle,
    pub columns: Vec<String>,
    pub query: Box<Statement>,
    pub materialized: Option<bool>,
    pub recursive: bool,
}

/// Named WINDOW definition: `window_name AS (window_spec)`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowDefinition {
    pub name: String,
    pub spec: WindowSpec,
}

// ═══════════════════════════════════════════════════════════════════════
// Set operations (UNION, INTERSECT, EXCEPT)
// ═══════════════════════════════════════════════════════════════════════

/// UNION / INTERSECT / EXCEPT between two or more queries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetOperationStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub op: SetOperationType,
    pub all: bool,
    pub left: Box<Statement>,
    pub right: Box<Statement>,
    pub order_by: Vec<OrderByItem>,
    pub limit: Option<Expr>,
    pub offset: Option<Expr>,
    /// T-SQL trailing query hint: the verbatim inner text of a statement-tail
    /// `OPTION ( ... )` clause. `None` when absent. See [`SelectStatement::query_options`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_options: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetOperationType {
    Union,
    Intersect,
    Except,
}

// ═══════════════════════════════════════════════════════════════════════
// SELECT items and FROM
// ═══════════════════════════════════════════════════════════════════════

/// An item in a SELECT list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(
    clippy::large_enum_variant,
    reason = "Keep the public SelectItem::Expr payload source compatible"
)]
pub enum SelectItem {
    /// `*`
    Wildcard,
    /// `table.*`
    QualifiedWildcard { table: String },
    /// An expression with optional alias: `expr AS alias`
    Expr {
        expr: Expr,
        alias: Option<String>,
        #[serde(default)]
        alias_quote_style: QuoteStyle,
    },
}

/// A FROM clause, now supporting subqueries and multiple tables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FromClause {
    pub source: TableSource,
}

/// A table source can be a table reference, subquery, or table function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TableSource {
    Table(TableRef),
    Subquery {
        query: Box<Statement>,
        alias: Option<String>,
        #[serde(default)]
        alias_quote_style: QuoteStyle,
    },
    TableFunction {
        name: String,
        args: Vec<Expr>,
        alias: Option<String>,
        #[serde(default)]
        alias_quote_style: QuoteStyle,
    },
    /// LATERAL subquery or function
    Lateral {
        source: Box<TableSource>,
    },
    /// UNNEST(array_expr)
    Unnest {
        expr: Box<Expr>,
        alias: Option<String>,
        #[serde(default)]
        alias_quote_style: QuoteStyle,
        with_offset: bool,
    },
    /// PIVOT (aggregate FOR column IN (values))
    Pivot {
        source: Box<TableSource>,
        aggregate: Box<Expr>,
        for_column: String,
        in_values: Vec<PivotValue>,
        alias: Option<String>,
        #[serde(default)]
        alias_quote_style: QuoteStyle,
    },
    /// UNPIVOT (value_column FOR name_column IN (columns))
    Unpivot {
        source: Box<TableSource>,
        value_column: String,
        for_column: String,
        in_columns: Vec<PivotValue>,
        alias: Option<String>,
        #[serde(default)]
        alias_quote_style: QuoteStyle,
    },
}

/// A value/column in a PIVOT IN list, optionally aliased.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PivotValue {
    pub value: Expr,
    pub alias: Option<String>,
    #[serde(default)]
    pub alias_quote_style: QuoteStyle,
}

/// A reference to a table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableRef {
    pub catalog: Option<String>,
    pub schema: Option<String>,
    pub name: String,
    pub alias: Option<String>,
    /// A table-level temporal or version selector.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporal: Option<TableTemporalClause>,
    /// How the table name was quoted in the source SQL.
    #[serde(default)]
    pub name_quote_style: QuoteStyle,
    /// How the alias was quoted in the source SQL.
    #[serde(default)]
    pub alias_quote_style: QuoteStyle,
}

/// A temporal or version selector attached to a table reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TableTemporalClause {
    Snowflake {
        position: SnowflakeTemporalPosition,
        selector: SnowflakeTemporalSelector,
        expression: Box<Expr>,
    },
    SystemTime(SystemTimeSpec),
    OracleFlashback(OracleFlashbackSpec),
    VersionAsOf {
        kind: VersionAsOfKind,
        expression: Box<Expr>,
    },
    SystemVersionAsOf {
        expression: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnowflakeTemporalPosition {
    At,
    Before,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnowflakeTemporalSelector {
    Offset,
    Timestamp,
    Statement,
    Stream,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SystemTimeSpec {
    AsOf(Box<Expr>),
    FromTo { start: Box<Expr>, end: Box<Expr> },
    BetweenAnd { start: Box<Expr>, end: Box<Expr> },
    ContainedIn { start: Box<Expr>, end: Box<Expr> },
    All,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OracleFlashbackSpec {
    AsOf {
        kind: OracleFlashbackKind,
        expression: Box<Expr>,
    },
    VersionsBetween {
        kind: OracleFlashbackKind,
        start: Box<Expr>,
        end: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OracleFlashbackKind {
    Scn,
    Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionAsOfKind {
    Version,
    Timestamp,
}

/// A JOIN clause.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinClause {
    pub join_type: JoinType,
    pub table: TableSource,
    pub on: Option<Expr>,
    pub using: Vec<String>,
}

/// The type of JOIN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JoinType {
    Inner,
    Left,
    Right,
    Full,
    Cross,
    /// NATURAL JOIN
    Natural,
    /// LATERAL JOIN
    Lateral,
}

/// An ORDER BY item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderByItem {
    pub expr: Expr,
    pub ascending: bool,
    /// NULLS FIRST / NULLS LAST
    pub nulls_first: Option<bool>,
}

// ═══════════════════════════════════════════════════════════════════════
// Expressions (the core of the AST)
// ═══════════════════════════════════════════════════════════════════════

/// An expression in SQL.
///
/// This enum is aligned with sqlglot's Expression class hierarchy.
/// Key additions over the basic implementation:
/// - Subquery, Exists, Cast, Extract, Window functions
/// - TypedString, Interval, Array/Struct constructors
/// - Postgres-style casting (`::`)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    /// A column reference, possibly qualified: `[catalog.][schema.]table.column`
    Column {
        table: Option<String>,
        name: String,
        /// How the column name was quoted in the source SQL.
        #[serde(default)]
        quote_style: QuoteStyle,
        /// How the table qualifier was quoted, if present.
        #[serde(default)]
        table_quote_style: QuoteStyle,
    },
    /// A numeric literal.
    Number(String),
    /// A string literal.
    StringLiteral(String),
    /// A national character string literal: `N'...'`.
    NationalStringLiteral(String),
    /// A boolean literal.
    Boolean(bool),
    /// NULL literal.
    Null,
    /// A binary operation: `left op right`
    BinaryOp {
        left: Box<Expr>,
        op: BinaryOperator,
        right: Box<Expr>,
    },
    /// A unary operation: `op expr`
    UnaryOp { op: UnaryOperator, expr: Box<Expr> },
    /// A function call: `name(args...)` with optional DISTINCT, ORDER BY, etc.
    Function {
        name: String,
        args: Vec<Expr>,
        distinct: bool,
        /// FILTER (WHERE expr) clause on aggregate
        filter: Option<Box<Expr>>,
        /// OVER window specification for window functions
        over: Option<WindowSpec>,
        /// Inline ORDER BY inside the argument list, or a trailing
        /// WITHIN GROUP (ORDER BY …) clause. Both surface forms are
        /// stored here; the generator picks the right emission based
        /// on `within_group`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        order_by: Vec<OrderByItem>,
        /// True iff the ORDER BY originally came from a trailing
        /// `WITHIN GROUP (ORDER BY …)` clause rather than an inline
        /// `ORDER BY` inside the argument list.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        within_group: bool,
    },
    /// `expr BETWEEN low AND high`
    Between {
        expr: Box<Expr>,
        low: Box<Expr>,
        high: Box<Expr>,
        negated: bool,
    },
    /// `expr IN (list...)` or `expr IN (subquery)`
    InList {
        expr: Box<Expr>,
        list: Vec<Expr>,
        negated: bool,
    },
    /// `expr IN (SELECT ...)`
    InSubquery {
        expr: Box<Expr>,
        subquery: Box<Statement>,
        negated: bool,
    },
    /// `expr op ANY(subexpr)` — PostgreSQL array/subquery comparison
    AnyOp {
        expr: Box<Expr>,
        op: BinaryOperator,
        right: Box<Expr>,
    },
    /// `expr op ALL(subexpr)` — PostgreSQL array/subquery comparison
    AllOp {
        expr: Box<Expr>,
        op: BinaryOperator,
        right: Box<Expr>,
    },
    /// `expr IS [NOT] NULL`
    IsNull { expr: Box<Expr>, negated: bool },
    /// `expr IS [NOT] TRUE` / `expr IS [NOT] FALSE`
    IsBool {
        expr: Box<Expr>,
        value: bool,
        negated: bool,
    },
    /// `expr [NOT] LIKE pattern [ESCAPE escape_char]`
    Like {
        expr: Box<Expr>,
        pattern: Box<Expr>,
        negated: bool,
        escape: Option<Box<Expr>>,
    },
    /// `expr [NOT] ILIKE pattern [ESCAPE escape_char]` (case-insensitive LIKE)
    ILike {
        expr: Box<Expr>,
        pattern: Box<Expr>,
        negated: bool,
        escape: Option<Box<Expr>>,
    },
    /// `expr [NOT] SIMILAR TO pattern [ESCAPE escape_char]`
    SimilarTo {
        expr: Box<Expr>,
        pattern: Box<Expr>,
        negated: bool,
        escape: Option<Box<Expr>>,
    },
    /// `CASE [operand] WHEN ... THEN ... ELSE ... END`
    Case {
        operand: Option<Box<Expr>>,
        when_clauses: Vec<(Expr, Expr)>,
        else_clause: Option<Box<Expr>>,
    },
    /// A parenthesized sub-expression.
    Nested(Box<Expr>),
    /// A wildcard `*` used in contexts like `COUNT(*)`.
    Wildcard,
    /// A scalar subquery: `(SELECT ...)`
    Subquery(Box<Statement>),
    /// `EXISTS (SELECT ...)`
    Exists {
        subquery: Box<Statement>,
        negated: bool,
    },
    /// `CAST(expr AS type)` or `expr::type` (PostgreSQL)
    Cast {
        expr: Box<Expr>,
        data_type: DataType,
    },
    /// `TRY_CAST(expr AS type)`
    TryCast {
        expr: Box<Expr>,
        data_type: DataType,
    },
    /// `EXTRACT(field FROM expr)`
    Extract {
        field: DateTimeField,
        expr: Box<Expr>,
    },
    /// `INTERVAL 'value' unit`
    Interval {
        value: Box<Expr>,
        unit: Option<DateTimeField>,
    },
    /// Array literal: `ARRAY[1, 2, 3]` or `[1, 2, 3]`
    ArrayLiteral(Vec<Expr>),
    /// Struct literal / row constructor: `(1, 'a', true)`
    Tuple(Vec<Expr>),
    /// `COALESCE(a, b, c)`
    Coalesce(Vec<Expr>),
    /// `IF(condition, true_val, false_val)` (MySQL, BigQuery)
    If {
        condition: Box<Expr>,
        true_val: Box<Expr>,
        false_val: Option<Box<Expr>>,
    },
    /// `NULLIF(a, b)`
    NullIf { expr: Box<Expr>, r#else: Box<Expr> },
    /// `expr COLLATE collation`
    Collate { expr: Box<Expr>, collation: String },
    /// `expr AT TIME ZONE zone`
    AtTimeZone { expr: Box<Expr>, zone: Box<Expr> },
    /// Parameter / placeholder: `$1`, `?`, `:name`
    Parameter(String),
    /// A type expression used in DDL contexts or CAST
    TypeExpr(DataType),
    /// `table.*` in expression context
    QualifiedWildcard { table: String },
    /// Star expression `*`
    Star,
    /// Alias expression: `expr AS name`
    Alias { expr: Box<Expr>, name: String },
    /// Array access: `expr[index]`
    ArrayIndex { expr: Box<Expr>, index: Box<Expr> },
    /// JSON access: `expr->key` or `expr->>key`
    JsonAccess {
        expr: Box<Expr>,
        path: Box<Expr>,
        /// false = ->, true = ->>
        as_text: bool,
    },
    /// Lambda expression: `x -> x + 1`
    Lambda {
        params: Vec<String>,
        body: Box<Expr>,
    },
    /// `DEFAULT` keyword in INSERT/UPDATE contexts
    Default,
    /// `CUBE(a, b, ...)` in GROUP BY clause
    Cube { exprs: Vec<Expr> },
    /// `ROLLUP(a, b, ...)` in GROUP BY clause
    Rollup { exprs: Vec<Expr> },
    /// `GROUPING SETS ((a, b), (c), ...)` in GROUP BY clause
    GroupingSets { sets: Vec<Expr> },
    /// A typed function expression with semantic awareness.
    /// Enables per-function, per-dialect code generation and transpilation.
    TypedFunction {
        func: TypedFunction,
        /// FILTER (WHERE expr) clause on aggregate
        filter: Option<Box<Expr>>,
        /// OVER window specification for window functions
        over: Option<WindowSpec>,
    },
    /// An expression with attached SQL comments.
    /// Wraps an inner expression so that comments survive transformations.
    Commented {
        expr: Box<Expr>,
        comments: Vec<String>,
    },
}

// ═══════════════════════════════════════════════════════════════════════
// Window specification
// ═══════════════════════════════════════════════════════════════════════

/// Window specification for window functions: OVER (PARTITION BY ... ORDER BY ... frame)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowSpec {
    /// Reference to a named window
    pub window_ref: Option<String>,
    pub partition_by: Vec<Expr>,
    pub order_by: Vec<OrderByItem>,
    pub frame: Option<WindowFrame>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowFrame {
    pub kind: WindowFrameKind,
    pub start: WindowFrameBound,
    pub end: Option<WindowFrameBound>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowFrameKind {
    Rows,
    Range,
    Groups,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WindowFrameBound {
    CurrentRow,
    Preceding(Option<Box<Expr>>), // None = UNBOUNDED PRECEDING
    Following(Option<Box<Expr>>), // None = UNBOUNDED FOLLOWING
}

// ═══════════════════════════════════════════════════════════════════════
// Date/time fields (for EXTRACT, INTERVAL)
// ═══════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateTimeField {
    Year,
    Quarter,
    Month,
    Week,
    Day,
    DayOfWeek,
    DayOfYear,
    Hour,
    Minute,
    Second,
    Millisecond,
    Microsecond,
    Nanosecond,
    Epoch,
    Timezone,
    TimezoneHour,
    TimezoneMinute,
    YearToMonth,
    DayToHour,
    DayToMinute,
    DayToSecond,
    HourToMinute,
    HourToSecond,
    MinuteToSecond,
    /// Monday week boundaries in a date difference (ordinary `DATEDIFF(WEEK)` counts Sundays).
    MondayWeek,
    /// Week 0 precedes the first Sunday of the calendar year.
    SundayWeek,
    /// Sunday = 1, Saturday = 7 (BigQuery `DAYOFWEEK`).
    SundayDayOfWeek,
}

// ═══════════════════════════════════════════════════════════════════════
// Trim type
// ═══════════════════════════════════════════════════════════════════════

/// The type of TRIM operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrimType {
    Leading,
    Trailing,
    Both,
}

// ═══════════════════════════════════════════════════════════════════════
// Typed function expressions
// ═══════════════════════════════════════════════════════════════════════

/// Typed function variants enabling per-function transpilation rules,
/// function signature validation, and dialect-specific code generation.
///
/// Each variant carries semantically typed arguments rather than a generic
/// `Vec<Expr>`, allowing the generator to emit dialect-specific SQL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TypedFunction {
    // ── Date/Time ──────────────────────────────────────────────────────
    /// `DATE_ADD(expr, interval)` — add an interval to a date/timestamp
    DateAdd {
        expr: Box<Expr>,
        interval: Box<Expr>,
        unit: Option<DateTimeField>,
    },
    /// Timestamp arithmetic, e.g. `TIMESTAMPADD(HOUR, 3, ts)`.
    TimestampAdd {
        expr: Box<Expr>,
        interval: Box<Expr>,
        unit: DateTimeField,
    },
    /// Count date-part boundaries; no unit denotes calendar days.
    DateDiff {
        start: Box<Expr>,
        end: Box<Expr>,
        unit: Option<DateTimeField>,
    },
    /// Count complete elapsed units, as in MySQL's `TIMESTAMPDIFF`.
    TimestampDiff {
        start: Box<Expr>,
        end: Box<Expr>,
        unit: DateTimeField,
    },
    /// `DATE_TRUNC(unit, expr)` — truncate to the given precision
    DateTrunc {
        unit: DateTimeField,
        expr: Box<Expr>,
    },
    /// `DATE_SUB(expr, interval)` — subtract an interval from a date
    DateSub {
        expr: Box<Expr>,
        interval: Box<Expr>,
        unit: Option<DateTimeField>,
    },
    /// `CURRENT_DATE`
    CurrentDate,
    /// `CURRENT_TIME` — returns the current time of day (ANSI / PostgreSQL).
    CurrentTime,
    /// `CURRENT_TIMESTAMP` / `NOW()` / `GETDATE()`
    CurrentTimestamp,
    /// `STR_TO_TIME(expr, format)` / `TO_TIMESTAMP` / `PARSE_DATETIME`
    StrToTime { expr: Box<Expr>, format: Box<Expr> },
    /// `TIME_TO_STR(expr, format)` / `DATE_FORMAT` / `FORMAT_DATETIME`
    TimeToStr { expr: Box<Expr>, format: Box<Expr> },
    /// `TS_OR_DS_TO_DATE(expr)` — convert timestamp or date-string to date
    TsOrDsToDate { expr: Box<Expr> },
    /// `YEAR(expr)` — extract year from a date/timestamp
    Year { expr: Box<Expr> },
    /// `MONTH(expr)` — extract month from a date/timestamp
    Month { expr: Box<Expr> },
    /// `DAY(expr)` — extract day from a date/timestamp
    Day { expr: Box<Expr> },

    // ── String ─────────────────────────────────────────────────────────
    /// `TRIM([LEADING|TRAILING|BOTH] [chars FROM] expr)`
    Trim {
        expr: Box<Expr>,
        trim_type: TrimType,
        trim_chars: Option<Box<Expr>>,
    },
    /// `SUBSTRING(expr, start [, length])` / `SUBSTR`
    Substring {
        expr: Box<Expr>,
        start: Box<Expr>,
        length: Option<Box<Expr>>,
    },
    /// `UPPER(expr)` / `UCASE`
    Upper { expr: Box<Expr> },
    /// `LOWER(expr)` / `LCASE`
    Lower { expr: Box<Expr> },
    /// `REGEXP_LIKE(expr, pattern [, flags])` / `~` (Postgres)
    RegexpLike {
        expr: Box<Expr>,
        pattern: Box<Expr>,
        flags: Option<Box<Expr>>,
    },
    /// `REGEXP_EXTRACT(expr, pattern [, group_index])`
    RegexpExtract {
        expr: Box<Expr>,
        pattern: Box<Expr>,
        group_index: Option<Box<Expr>>,
    },
    /// `REGEXP_REPLACE(expr, pattern, replacement [, flags])`
    RegexpReplace {
        expr: Box<Expr>,
        pattern: Box<Expr>,
        replacement: Box<Expr>,
        flags: Option<Box<Expr>>,
    },
    /// `CONCAT_WS(separator, expr, ...)`
    ConcatWs {
        separator: Box<Expr>,
        exprs: Vec<Expr>,
    },
    /// `SPLIT(expr, delimiter)` / `STRING_SPLIT`
    Split {
        expr: Box<Expr>,
        delimiter: Box<Expr>,
    },
    /// `INITCAP(expr)` — capitalize first letter of each word
    Initcap { expr: Box<Expr> },
    /// `LENGTH(expr)` / `LEN`
    Length { expr: Box<Expr> },
    /// `REPLACE(expr, from, to)`
    Replace {
        expr: Box<Expr>,
        from: Box<Expr>,
        to: Box<Expr>,
    },
    /// `REVERSE(expr)`
    Reverse { expr: Box<Expr> },
    /// `LEFT(expr, n)`
    Left { expr: Box<Expr>, n: Box<Expr> },
    /// `RIGHT(expr, n)`
    Right { expr: Box<Expr>, n: Box<Expr> },
    /// `LPAD(expr, length [, pad])`
    Lpad {
        expr: Box<Expr>,
        length: Box<Expr>,
        pad: Option<Box<Expr>>,
    },
    /// `RPAD(expr, length [, pad])`
    Rpad {
        expr: Box<Expr>,
        length: Box<Expr>,
        pad: Option<Box<Expr>>,
    },

    // ── Aggregate ──────────────────────────────────────────────────────
    /// `COUNT(expr)` or `COUNT(DISTINCT expr)` or `COUNT(*)`
    Count { expr: Box<Expr>, distinct: bool },
    /// `SUM([DISTINCT] expr)`
    Sum { expr: Box<Expr>, distinct: bool },
    /// `AVG([DISTINCT] expr)`
    Avg { expr: Box<Expr>, distinct: bool },
    /// `MIN(expr)`
    Min { expr: Box<Expr> },
    /// `MAX(expr)`
    Max { expr: Box<Expr> },
    /// `ARRAY_AGG([DISTINCT] expr)` / `LIST` / `COLLECT_LIST`
    ArrayAgg { expr: Box<Expr>, distinct: bool },
    /// `APPROX_DISTINCT(expr)` / `APPROX_COUNT_DISTINCT`
    ApproxDistinct { expr: Box<Expr> },
    /// `VARIANCE(expr)` / `VAR_SAMP` (sample variance)
    Variance { expr: Box<Expr> },
    /// `VAR_POP(expr)` (population variance)
    VariancePop { expr: Box<Expr> },
    /// `STDDEV(expr)` / `STDDEV_SAMP` (sample standard deviation)
    Stddev { expr: Box<Expr> },
    /// `STDDEV_POP(expr)` (population standard deviation)
    StddevPop { expr: Box<Expr> },
    /// `GROUP_CONCAT([DISTINCT] expr [, ...] [ORDER BY ...] [SEPARATOR sep])` (MySQL)
    /// / `STRING_AGG(expr, sep [ORDER BY ...])` (Postgres/BigQuery/TSQL)
    /// / `LISTAGG(expr, sep [WITHIN GROUP (ORDER BY ...)])` (Oracle/Redshift/Snowflake)
    /// / `GROUP_CONCAT(expr, sep)` (SQLite)
    GroupConcat {
        /// The expression(s) being concatenated. MySQL allows multiple positional
        /// args which are implicitly concatenated; most other dialects accept one.
        exprs: Vec<Expr>,
        /// Optional separator. When absent, dialect default applies (`,` for MySQL).
        separator: Option<Box<Expr>>,
        /// Optional ORDER BY clause for the aggregate input.
        order_by: Vec<OrderByItem>,
        /// DISTINCT modifier on input rows.
        distinct: bool,
    },

    // ── Array ──────────────────────────────────────────────────────────
    /// `ARRAY_CONCAT(arr1, arr2)` / `ARRAY_CAT`
    ArrayConcat { arrays: Vec<Expr> },
    /// `ARRAY_CONTAINS(array, element)` / `ARRAY_POSITION`
    ArrayContains {
        array: Box<Expr>,
        element: Box<Expr>,
    },
    /// `ARRAY_SIZE(expr)` / `ARRAY_LENGTH` / `CARDINALITY`
    ArraySize { expr: Box<Expr> },
    /// `EXPLODE(expr)` — Hive/Spark array expansion
    Explode { expr: Box<Expr> },
    /// `GENERATE_SERIES(start, stop [, step])`
    GenerateSeries {
        start: Box<Expr>,
        stop: Box<Expr>,
        step: Option<Box<Expr>>,
    },
    /// `FLATTEN(expr)` — flatten nested arrays
    Flatten { expr: Box<Expr> },

    // ── JSON ───────────────────────────────────────────────────────────
    /// `JSON_EXTRACT(expr, path)` / `JSON_VALUE` / `->` (Postgres)
    JSONExtract { expr: Box<Expr>, path: Box<Expr> },
    /// `JSON_EXTRACT_SCALAR(expr, path)` / `->>`
    JSONExtractScalar { expr: Box<Expr>, path: Box<Expr> },
    /// `PARSE_JSON(expr)` / `JSON_PARSE`
    ParseJSON { expr: Box<Expr> },
    /// `JSON_FORMAT(expr)` / `TO_JSON`
    JSONFormat { expr: Box<Expr> },

    // ── Window ─────────────────────────────────────────────────────────
    /// `ROW_NUMBER()`
    RowNumber,
    /// `RANK()`
    Rank,
    /// `DENSE_RANK()`
    DenseRank,
    /// `NTILE(n)`
    NTile { n: Box<Expr> },
    /// `LEAD(expr [, offset [, default]])`
    Lead {
        expr: Box<Expr>,
        offset: Option<Box<Expr>>,
        default: Option<Box<Expr>>,
    },
    /// `LAG(expr [, offset [, default]])`
    Lag {
        expr: Box<Expr>,
        offset: Option<Box<Expr>>,
        default: Option<Box<Expr>>,
    },
    /// `FIRST_VALUE(expr)`
    FirstValue { expr: Box<Expr> },
    /// `LAST_VALUE(expr)`
    LastValue { expr: Box<Expr> },

    // ── Math ───────────────────────────────────────────────────────────
    /// `ABS(expr)`
    Abs { expr: Box<Expr> },
    /// `CEIL(expr)` / `CEILING`
    Ceil { expr: Box<Expr> },
    /// `FLOOR(expr)`
    Floor { expr: Box<Expr> },
    /// `ROUND(expr [, decimals])`
    Round {
        expr: Box<Expr>,
        decimals: Option<Box<Expr>>,
    },
    /// `LOG(expr [, base])` — semantics vary by dialect
    Log {
        expr: Box<Expr>,
        base: Option<Box<Expr>>,
    },
    /// `LN(expr)` — natural logarithm
    Ln { expr: Box<Expr> },
    /// `POW(base, exponent)` / `POWER`
    Pow {
        base: Box<Expr>,
        exponent: Box<Expr>,
    },
    /// `SQRT(expr)`
    Sqrt { expr: Box<Expr> },
    /// `GREATEST(expr, ...)`
    Greatest { exprs: Vec<Expr> },
    /// `LEAST(expr, ...)`
    Least { exprs: Vec<Expr> },
    /// `MOD(a, b)` — modulo function
    Mod { left: Box<Expr>, right: Box<Expr> },

    // ── Conversion ─────────────────────────────────────────────────────
    /// `HEX(expr)` / `TO_HEX`
    Hex { expr: Box<Expr> },
    /// `UNHEX(expr)` / `FROM_HEX`
    Unhex { expr: Box<Expr> },
    /// `MD5(expr)`
    Md5 { expr: Box<Expr> },
    /// `SHA(expr)` / `SHA1`
    Sha { expr: Box<Expr> },
    /// `SHA2(expr, bit_length)` — SHA-256/SHA-512
    Sha2 {
        expr: Box<Expr>,
        bit_length: Box<Expr>,
    },
    /// ClickHouse's unsigned, whole-second `toUnixTimestamp`, not `EXTRACT(EPOCH)`.
    UnixTimestamp { expr: Box<Expr> },
    /// SQL Server implicitly converts text operands to datetime2 for `DATEDIFF`.
    TsqlDateDiff {
        start: Box<Expr>,
        end: Box<Expr>,
        unit: DateTimeField,
    },
}

impl TypedFunction {
    /// Walk child expressions, calling `visitor` on each.
    pub fn walk_children<F>(&self, visitor: &mut F)
    where
        F: FnMut(&Expr) -> bool,
    {
        match self {
            // Date/Time
            TypedFunction::DateAdd { expr, interval, .. }
            | TypedFunction::TimestampAdd { expr, interval, .. }
            | TypedFunction::DateSub { expr, interval, .. } => {
                expr.walk(visitor);
                interval.walk(visitor);
            }
            TypedFunction::DateDiff { start, end, .. }
            | TypedFunction::TsqlDateDiff { start, end, .. }
            | TypedFunction::TimestampDiff { start, end, .. } => {
                start.walk(visitor);
                end.walk(visitor);
            }
            TypedFunction::DateTrunc { expr, .. } => expr.walk(visitor),
            TypedFunction::CurrentDate
            | TypedFunction::CurrentTime
            | TypedFunction::CurrentTimestamp => {}
            TypedFunction::StrToTime { expr, format }
            | TypedFunction::TimeToStr { expr, format } => {
                expr.walk(visitor);
                format.walk(visitor);
            }
            TypedFunction::UnixTimestamp { expr }
            | TypedFunction::TsOrDsToDate { expr }
            | TypedFunction::Year { expr }
            | TypedFunction::Month { expr }
            | TypedFunction::Day { expr } => expr.walk(visitor),

            // String
            TypedFunction::Trim {
                expr, trim_chars, ..
            } => {
                expr.walk(visitor);
                if let Some(c) = trim_chars {
                    c.walk(visitor);
                }
            }
            TypedFunction::Substring {
                expr,
                start,
                length,
            } => {
                expr.walk(visitor);
                start.walk(visitor);
                if let Some(l) = length {
                    l.walk(visitor);
                }
            }
            TypedFunction::Upper { expr }
            | TypedFunction::Lower { expr }
            | TypedFunction::Initcap { expr }
            | TypedFunction::Length { expr }
            | TypedFunction::Reverse { expr } => expr.walk(visitor),
            TypedFunction::RegexpLike {
                expr,
                pattern,
                flags,
            } => {
                expr.walk(visitor);
                pattern.walk(visitor);
                if let Some(f) = flags {
                    f.walk(visitor);
                }
            }
            TypedFunction::RegexpExtract {
                expr,
                pattern,
                group_index,
            } => {
                expr.walk(visitor);
                pattern.walk(visitor);
                if let Some(g) = group_index {
                    g.walk(visitor);
                }
            }
            TypedFunction::RegexpReplace {
                expr,
                pattern,
                replacement,
                flags,
            } => {
                expr.walk(visitor);
                pattern.walk(visitor);
                replacement.walk(visitor);
                if let Some(f) = flags {
                    f.walk(visitor);
                }
            }
            TypedFunction::ConcatWs { separator, exprs } => {
                separator.walk(visitor);
                for e in exprs {
                    e.walk(visitor);
                }
            }
            TypedFunction::Split { expr, delimiter } => {
                expr.walk(visitor);
                delimiter.walk(visitor);
            }
            TypedFunction::Replace { expr, from, to } => {
                expr.walk(visitor);
                from.walk(visitor);
                to.walk(visitor);
            }
            TypedFunction::Left { expr, n } | TypedFunction::Right { expr, n } => {
                expr.walk(visitor);
                n.walk(visitor);
            }
            TypedFunction::Lpad { expr, length, pad }
            | TypedFunction::Rpad { expr, length, pad } => {
                expr.walk(visitor);
                length.walk(visitor);
                if let Some(p) = pad {
                    p.walk(visitor);
                }
            }

            // Aggregate
            TypedFunction::Count { expr, .. }
            | TypedFunction::Sum { expr, .. }
            | TypedFunction::Avg { expr, .. }
            | TypedFunction::Min { expr }
            | TypedFunction::Max { expr }
            | TypedFunction::ArrayAgg { expr, .. }
            | TypedFunction::ApproxDistinct { expr }
            | TypedFunction::Variance { expr }
            | TypedFunction::VariancePop { expr }
            | TypedFunction::Stddev { expr }
            | TypedFunction::StddevPop { expr } => expr.walk(visitor),
            TypedFunction::GroupConcat {
                exprs,
                separator,
                order_by,
                ..
            } => {
                for e in exprs {
                    e.walk(visitor);
                }
                if let Some(s) = separator {
                    s.walk(visitor);
                }
                for o in order_by {
                    o.expr.walk(visitor);
                }
            }

            // Array
            TypedFunction::ArrayConcat { arrays } => {
                for a in arrays {
                    a.walk(visitor);
                }
            }
            TypedFunction::ArrayContains { array, element } => {
                array.walk(visitor);
                element.walk(visitor);
            }
            TypedFunction::ArraySize { expr }
            | TypedFunction::Explode { expr }
            | TypedFunction::Flatten { expr } => expr.walk(visitor),
            TypedFunction::GenerateSeries { start, stop, step } => {
                start.walk(visitor);
                stop.walk(visitor);
                if let Some(s) = step {
                    s.walk(visitor);
                }
            }

            // JSON
            TypedFunction::JSONExtract { expr, path }
            | TypedFunction::JSONExtractScalar { expr, path } => {
                expr.walk(visitor);
                path.walk(visitor);
            }
            TypedFunction::ParseJSON { expr } | TypedFunction::JSONFormat { expr } => {
                expr.walk(visitor)
            }

            // Window
            TypedFunction::RowNumber | TypedFunction::Rank | TypedFunction::DenseRank => {}
            TypedFunction::NTile { n } => n.walk(visitor),
            TypedFunction::Lead {
                expr,
                offset,
                default,
            }
            | TypedFunction::Lag {
                expr,
                offset,
                default,
            } => {
                expr.walk(visitor);
                if let Some(o) = offset {
                    o.walk(visitor);
                }
                if let Some(d) = default {
                    d.walk(visitor);
                }
            }
            TypedFunction::FirstValue { expr } | TypedFunction::LastValue { expr } => {
                expr.walk(visitor)
            }

            // Math
            TypedFunction::Abs { expr }
            | TypedFunction::Ceil { expr }
            | TypedFunction::Floor { expr }
            | TypedFunction::Ln { expr }
            | TypedFunction::Sqrt { expr } => expr.walk(visitor),
            TypedFunction::Round { expr, decimals } => {
                expr.walk(visitor);
                if let Some(d) = decimals {
                    d.walk(visitor);
                }
            }
            TypedFunction::Log { expr, base } => {
                expr.walk(visitor);
                if let Some(b) = base {
                    b.walk(visitor);
                }
            }
            TypedFunction::Pow { base, exponent } => {
                base.walk(visitor);
                exponent.walk(visitor);
            }
            TypedFunction::Greatest { exprs } | TypedFunction::Least { exprs } => {
                for e in exprs {
                    e.walk(visitor);
                }
            }
            TypedFunction::Mod { left, right } => {
                left.walk(visitor);
                right.walk(visitor);
            }

            // Conversion
            TypedFunction::Hex { expr }
            | TypedFunction::Unhex { expr }
            | TypedFunction::Md5 { expr }
            | TypedFunction::Sha { expr } => expr.walk(visitor),
            TypedFunction::Sha2 { expr, bit_length } => {
                expr.walk(visitor);
                bit_length.walk(visitor);
            }
        }
    }

    /// Apply `func` bottom-up to each node in every operand subtree.
    /// For callbacks that already recurse, use [`Self::transform_children_shallow`].
    #[must_use]
    pub fn transform_children<F>(self, func: &F) -> TypedFunction
    where
        F: Fn(Expr) -> Expr,
    {
        self.transform_children_shallow(&|e| e.transform(func))
    }

    /// Apply `func` once per direct operand, without visiting its descendants.
    #[must_use]
    pub fn transform_children_shallow(self, func: &dyn Fn(Expr) -> Expr) -> TypedFunction {
        match self {
            // Date/Time
            TypedFunction::DateAdd {
                expr,
                interval,
                unit,
            } => TypedFunction::DateAdd {
                expr: Box::new(func(*expr)),
                interval: Box::new(func(*interval)),
                unit,
            },
            TypedFunction::TimestampAdd {
                expr,
                interval,
                unit,
            } => TypedFunction::TimestampAdd {
                expr: Box::new(func(*expr)),
                interval: Box::new(func(*interval)),
                unit,
            },
            TypedFunction::DateDiff { start, end, unit } => TypedFunction::DateDiff {
                start: Box::new(func(*start)),
                end: Box::new(func(*end)),
                unit,
            },
            TypedFunction::TsqlDateDiff { start, end, unit } => TypedFunction::TsqlDateDiff {
                start: Box::new(func(*start)),
                end: Box::new(func(*end)),
                unit,
            },
            TypedFunction::TimestampDiff { start, end, unit } => TypedFunction::TimestampDiff {
                start: Box::new(func(*start)),
                end: Box::new(func(*end)),
                unit,
            },
            TypedFunction::DateTrunc { unit, expr } => TypedFunction::DateTrunc {
                unit,
                expr: Box::new(func(*expr)),
            },
            TypedFunction::DateSub {
                expr,
                interval,
                unit,
            } => TypedFunction::DateSub {
                expr: Box::new(func(*expr)),
                interval: Box::new(func(*interval)),
                unit,
            },
            TypedFunction::CurrentDate => TypedFunction::CurrentDate,
            TypedFunction::CurrentTime => TypedFunction::CurrentTime,
            TypedFunction::CurrentTimestamp => TypedFunction::CurrentTimestamp,
            TypedFunction::StrToTime { expr, format } => TypedFunction::StrToTime {
                expr: Box::new(func(*expr)),
                format: Box::new(func(*format)),
            },
            TypedFunction::TimeToStr { expr, format } => TypedFunction::TimeToStr {
                expr: Box::new(func(*expr)),
                format: Box::new(func(*format)),
            },
            TypedFunction::TsOrDsToDate { expr } => TypedFunction::TsOrDsToDate {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::UnixTimestamp { expr } => TypedFunction::UnixTimestamp {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Year { expr } => TypedFunction::Year {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Month { expr } => TypedFunction::Month {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Day { expr } => TypedFunction::Day {
                expr: Box::new(func(*expr)),
            },

            // String
            TypedFunction::Trim {
                expr,
                trim_type,
                trim_chars,
            } => TypedFunction::Trim {
                expr: Box::new(func(*expr)),
                trim_type,
                trim_chars: trim_chars.map(|c| Box::new(func(*c))),
            },
            TypedFunction::Substring {
                expr,
                start,
                length,
            } => TypedFunction::Substring {
                expr: Box::new(func(*expr)),
                start: Box::new(func(*start)),
                length: length.map(|l| Box::new(func(*l))),
            },
            TypedFunction::Upper { expr } => TypedFunction::Upper {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Lower { expr } => TypedFunction::Lower {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::RegexpLike {
                expr,
                pattern,
                flags,
            } => TypedFunction::RegexpLike {
                expr: Box::new(func(*expr)),
                pattern: Box::new(func(*pattern)),
                flags: flags.map(|f| Box::new(func(*f))),
            },
            TypedFunction::RegexpExtract {
                expr,
                pattern,
                group_index,
            } => TypedFunction::RegexpExtract {
                expr: Box::new(func(*expr)),
                pattern: Box::new(func(*pattern)),
                group_index: group_index.map(|g| Box::new(func(*g))),
            },
            TypedFunction::RegexpReplace {
                expr,
                pattern,
                replacement,
                flags,
            } => TypedFunction::RegexpReplace {
                expr: Box::new(func(*expr)),
                pattern: Box::new(func(*pattern)),
                replacement: Box::new(func(*replacement)),
                flags: flags.map(|f| Box::new(func(*f))),
            },
            TypedFunction::ConcatWs { separator, exprs } => TypedFunction::ConcatWs {
                separator: Box::new(func(*separator)),
                exprs: exprs.into_iter().map(func).collect(),
            },
            TypedFunction::Split { expr, delimiter } => TypedFunction::Split {
                expr: Box::new(func(*expr)),
                delimiter: Box::new(func(*delimiter)),
            },
            TypedFunction::Initcap { expr } => TypedFunction::Initcap {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Length { expr } => TypedFunction::Length {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Replace { expr, from, to } => TypedFunction::Replace {
                expr: Box::new(func(*expr)),
                from: Box::new(func(*from)),
                to: Box::new(func(*to)),
            },
            TypedFunction::Reverse { expr } => TypedFunction::Reverse {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Left { expr, n } => TypedFunction::Left {
                expr: Box::new(func(*expr)),
                n: Box::new(func(*n)),
            },
            TypedFunction::Right { expr, n } => TypedFunction::Right {
                expr: Box::new(func(*expr)),
                n: Box::new(func(*n)),
            },
            TypedFunction::Lpad { expr, length, pad } => TypedFunction::Lpad {
                expr: Box::new(func(*expr)),
                length: Box::new(func(*length)),
                pad: pad.map(|p| Box::new(func(*p))),
            },
            TypedFunction::Rpad { expr, length, pad } => TypedFunction::Rpad {
                expr: Box::new(func(*expr)),
                length: Box::new(func(*length)),
                pad: pad.map(|p| Box::new(func(*p))),
            },

            // Aggregate
            TypedFunction::Count { expr, distinct } => TypedFunction::Count {
                expr: Box::new(func(*expr)),
                distinct,
            },
            TypedFunction::Sum { expr, distinct } => TypedFunction::Sum {
                expr: Box::new(func(*expr)),
                distinct,
            },
            TypedFunction::Avg { expr, distinct } => TypedFunction::Avg {
                expr: Box::new(func(*expr)),
                distinct,
            },
            TypedFunction::Min { expr } => TypedFunction::Min {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Max { expr } => TypedFunction::Max {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::ArrayAgg { expr, distinct } => TypedFunction::ArrayAgg {
                expr: Box::new(func(*expr)),
                distinct,
            },
            TypedFunction::ApproxDistinct { expr } => TypedFunction::ApproxDistinct {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Variance { expr } => TypedFunction::Variance {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::VariancePop { expr } => TypedFunction::VariancePop {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Stddev { expr } => TypedFunction::Stddev {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::StddevPop { expr } => TypedFunction::StddevPop {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::GroupConcat {
                exprs,
                separator,
                order_by,
                distinct,
            } => TypedFunction::GroupConcat {
                exprs: exprs.into_iter().map(func).collect(),
                separator: separator.map(|s| Box::new(func(*s))),
                order_by: order_by
                    .into_iter()
                    .map(|o| OrderByItem {
                        expr: func(o.expr),
                        ascending: o.ascending,
                        nulls_first: o.nulls_first,
                    })
                    .collect(),
                distinct,
            },

            // Array
            TypedFunction::ArrayConcat { arrays } => TypedFunction::ArrayConcat {
                arrays: arrays.into_iter().map(func).collect(),
            },
            TypedFunction::ArrayContains { array, element } => TypedFunction::ArrayContains {
                array: Box::new(func(*array)),
                element: Box::new(func(*element)),
            },
            TypedFunction::ArraySize { expr } => TypedFunction::ArraySize {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Explode { expr } => TypedFunction::Explode {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::GenerateSeries { start, stop, step } => TypedFunction::GenerateSeries {
                start: Box::new(func(*start)),
                stop: Box::new(func(*stop)),
                step: step.map(|s| Box::new(func(*s))),
            },
            TypedFunction::Flatten { expr } => TypedFunction::Flatten {
                expr: Box::new(func(*expr)),
            },

            // JSON
            TypedFunction::JSONExtract { expr, path } => TypedFunction::JSONExtract {
                expr: Box::new(func(*expr)),
                path: Box::new(func(*path)),
            },
            TypedFunction::JSONExtractScalar { expr, path } => TypedFunction::JSONExtractScalar {
                expr: Box::new(func(*expr)),
                path: Box::new(func(*path)),
            },
            TypedFunction::ParseJSON { expr } => TypedFunction::ParseJSON {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::JSONFormat { expr } => TypedFunction::JSONFormat {
                expr: Box::new(func(*expr)),
            },

            // Window
            TypedFunction::RowNumber => TypedFunction::RowNumber,
            TypedFunction::Rank => TypedFunction::Rank,
            TypedFunction::DenseRank => TypedFunction::DenseRank,
            TypedFunction::NTile { n } => TypedFunction::NTile {
                n: Box::new(func(*n)),
            },
            TypedFunction::Lead {
                expr,
                offset,
                default,
            } => TypedFunction::Lead {
                expr: Box::new(func(*expr)),
                offset: offset.map(|o| Box::new(func(*o))),
                default: default.map(|d| Box::new(func(*d))),
            },
            TypedFunction::Lag {
                expr,
                offset,
                default,
            } => TypedFunction::Lag {
                expr: Box::new(func(*expr)),
                offset: offset.map(|o| Box::new(func(*o))),
                default: default.map(|d| Box::new(func(*d))),
            },
            TypedFunction::FirstValue { expr } => TypedFunction::FirstValue {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::LastValue { expr } => TypedFunction::LastValue {
                expr: Box::new(func(*expr)),
            },

            // Math
            TypedFunction::Abs { expr } => TypedFunction::Abs {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Ceil { expr } => TypedFunction::Ceil {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Floor { expr } => TypedFunction::Floor {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Round { expr, decimals } => TypedFunction::Round {
                expr: Box::new(func(*expr)),
                decimals: decimals.map(|d| Box::new(func(*d))),
            },
            TypedFunction::Log { expr, base } => TypedFunction::Log {
                expr: Box::new(func(*expr)),
                base: base.map(|b| Box::new(func(*b))),
            },
            TypedFunction::Ln { expr } => TypedFunction::Ln {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Pow { base, exponent } => TypedFunction::Pow {
                base: Box::new(func(*base)),
                exponent: Box::new(func(*exponent)),
            },
            TypedFunction::Sqrt { expr } => TypedFunction::Sqrt {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Greatest { exprs } => TypedFunction::Greatest {
                exprs: exprs.into_iter().map(func).collect(),
            },
            TypedFunction::Least { exprs } => TypedFunction::Least {
                exprs: exprs.into_iter().map(func).collect(),
            },
            TypedFunction::Mod { left, right } => TypedFunction::Mod {
                left: Box::new(func(*left)),
                right: Box::new(func(*right)),
            },

            // Conversion
            TypedFunction::Hex { expr } => TypedFunction::Hex {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Unhex { expr } => TypedFunction::Unhex {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Md5 { expr } => TypedFunction::Md5 {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Sha { expr } => TypedFunction::Sha {
                expr: Box::new(func(*expr)),
            },
            TypedFunction::Sha2 { expr, bit_length } => TypedFunction::Sha2 {
                expr: Box::new(func(*expr)),
                bit_length: Box::new(func(*bit_length)),
            },
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Operators
// ═══════════════════════════════════════════════════════════════════════

/// Binary operators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOperator {
    Plus,
    Minus,
    Multiply,
    Divide,
    Modulo,
    Eq,
    Neq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    And,
    Or,
    Xor,
    Concat,
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    ShiftLeft,
    ShiftRight,
    /// `->` JSON access operator
    Arrow,
    /// `->>` JSON text access
    DoubleArrow,
    /// `#>` JSON path access operator
    HashArrow,
    /// `#>>` JSON path text access operator
    HashDoubleArrow,
    /// `@>` PostgreSQL "contains" (arrays / jsonb / range)
    AtArrow,
    /// `<@` PostgreSQL "is contained by"
    ArrowAt,
}

/// Unary operators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOperator {
    Not,
    Minus,
    Plus,
    BitwiseNot,
}

// ═══════════════════════════════════════════════════════════════════════
// DML statements
// ═══════════════════════════════════════════════════════════════════════

/// An INSERT statement, now supporting INSERT ... SELECT and ON CONFLICT.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InsertStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub table: TableRef,
    pub columns: Vec<String>,
    pub source: InsertSource,
    /// ON CONFLICT / ON DUPLICATE KEY
    pub on_conflict: Option<OnConflict>,
    /// RETURNING clause
    pub returning: Vec<SelectItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InsertSource {
    Values(Vec<Vec<Expr>>),
    Query(Box<Statement>),
    Default,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnConflict {
    pub columns: Vec<String>,
    pub action: ConflictAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConflictAction {
    DoNothing,
    DoUpdate(Vec<(String, Expr)>),
}

/// An UPDATE statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub table: TableRef,
    pub assignments: Vec<(String, Expr)>,
    pub from: Option<FromClause>,
    /// Joins following the UPDATE FROM relation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<JoinClause>,
    pub where_clause: Option<Expr>,
    pub returning: Vec<SelectItem>,
}

/// A DELETE statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub table: TableRef,
    pub using: Option<FromClause>,
    pub where_clause: Option<Expr>,
    pub returning: Vec<SelectItem>,
}

// ═══════════════════════════════════════════════════════════════════════
// MERGE statement
// ═══════════════════════════════════════════════════════════════════════

/// A MERGE (UPSERT) statement.
///
/// MERGE INTO target USING source ON condition
///   WHEN MATCHED THEN UPDATE SET ...
///   WHEN NOT MATCHED THEN INSERT ...
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub target: TableRef,
    pub source: TableSource,
    pub on: Expr,
    pub clauses: Vec<MergeClause>,
    /// OUTPUT clause (T-SQL extension)
    pub output: Vec<SelectItem>,
}

/// A single WHEN MATCHED / WHEN NOT MATCHED clause in a MERGE statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeClause {
    pub kind: MergeClauseKind,
    /// Optional additional condition: `WHEN MATCHED AND <condition>`
    pub condition: Option<Expr>,
    pub action: MergeAction,
}

/// The kind of WHEN clause in a MERGE statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MergeClauseKind {
    /// WHEN MATCHED
    Matched,
    /// WHEN NOT MATCHED (BY TARGET) — standard SQL and most dialects
    NotMatched,
    /// WHEN NOT MATCHED BY SOURCE — T-SQL extension
    NotMatchedBySource,
}

/// The action to take in a MERGE WHEN clause.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MergeAction {
    /// UPDATE SET col = val, ...
    Update(Vec<(String, Expr)>),
    /// INSERT (columns) VALUES (values)
    Insert {
        columns: Vec<String>,
        values: Vec<Expr>,
    },
    /// INSERT ROW (BigQuery)
    InsertRow,
    /// DELETE
    Delete,
}

// ═══════════════════════════════════════════════════════════════════════
// DDL statements
// ═══════════════════════════════════════════════════════════════════════

/// A CREATE TABLE statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateTableStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub if_not_exists: bool,
    pub temporary: bool,
    pub table: TableRef,
    pub columns: Vec<ColumnDef>,
    pub constraints: Vec<TableConstraint>,
    /// Properties from the CTAS `WITH` clause, in source order
    ///
    /// SQL generation ignores them when `as_select` is `None`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with_properties: Vec<TableProperty>,
    /// CREATE TABLE ... AS SELECT ...
    pub as_select: Option<Box<Statement>>,
    /// `Some(true)` for `WITH DATA`, `Some(false)` for `WITH NO DATA`
    ///
    /// `None` when no separate population clause was parsed. Unparsed query
    /// text may contain the clause
    ///
    /// SQL generation ignores this field when `as_select` is `None`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with_data: Option<bool>,
}

/// A named table property with an expression value
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableProperty {
    pub name: String,
    /// Quoting used for the property name in the source SQL
    #[serde(default)]
    pub quote_style: QuoteStyle,
    pub value: Expr,
}

/// Table-level constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TableConstraint {
    PrimaryKey {
        name: Option<String>,
        columns: Vec<String>,
    },
    Unique {
        name: Option<String>,
        columns: Vec<String>,
    },
    ForeignKey {
        name: Option<String>,
        columns: Vec<String>,
        ref_table: TableRef,
        ref_columns: Vec<String>,
        on_delete: Option<ReferentialAction>,
        on_update: Option<ReferentialAction>,
    },
    Check {
        name: Option<String>,
        expr: Expr,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReferentialAction {
    Cascade,
    Restrict,
    NoAction,
    SetNull,
    SetDefault,
}

/// A column definition in CREATE TABLE.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnDef {
    pub name: String,
    pub data_type: DataType,
    pub nullable: Option<bool>,
    pub default: Option<Expr>,
    pub primary_key: bool,
    pub unique: bool,
    pub auto_increment: bool,
    pub collation: Option<String>,
    pub comment: Option<String>,
}

/// ALTER TABLE statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlterTableStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub table: TableRef,
    pub actions: Vec<AlterTableAction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AlterTableAction {
    AddColumn(ColumnDef),
    DropColumn { name: String, if_exists: bool },
    RenameColumn { old_name: String, new_name: String },
    AlterColumnType { name: String, data_type: DataType },
    AddConstraint(TableConstraint),
    DropConstraint { name: String },
    RenameTable { new_name: String },
}

/// CREATE VIEW statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateViewStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub name: TableRef,
    pub columns: Vec<String>,
    pub query: Box<Statement>,
    pub or_replace: bool,
    pub materialized: bool,
    pub if_not_exists: bool,
}

/// DROP VIEW statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DropViewStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub name: TableRef,
    pub if_exists: bool,
    pub materialized: bool,
}

/// TRUNCATE TABLE statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TruncateStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub table: TableRef,
}

/// Transaction control statements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransactionStatement {
    Begin,
    Commit,
    Rollback,
    Savepoint(String),
    ReleaseSavepoint(String),
    RollbackTo(String),
}

/// EXPLAIN statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplainStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub analyze: bool,
    pub statement: Box<Statement>,
}

/// USE database statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UseStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub name: String,
}

/// A raw-tail statement preserved verbatim for round-tripping.
///
/// Used for statements the parser accepts but does not model in detail —
/// `SET`, `SHOW`, `GO`, `DECLARE`, `COMMENT ON …`, `ANALYZE`, `DESCRIBE`,
/// `LOAD`, `EXPLAIN (FORMAT …)`, vendor-specific `ALTER TABLE` tails,
/// `CREATE OPERATOR/AGGREGATE/SEQUENCE/…`, etc. The verb sequence is
/// preserved in `kind` and the remainder of the statement (up to the next
/// `;` or EOF) is captured in `body` exactly as it appeared in the input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    /// Leading verb(s), uppercased — e.g. "SET", "SHOW", "GO",
    /// "DECLARE", "COMMENT ON", "ANALYZE", "DESCRIBE", "LOAD",
    /// "CREATE OPERATOR", "ALTER TABLE", "REM".
    pub kind: String,
    /// Raw tail of the statement (everything after `kind`), reproduced
    /// verbatim so round-tripping preserves the original wording.
    pub body: String,
}

/// A DROP TABLE statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DropTableStatement {
    /// Comments attached to this statement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
    pub if_exists: bool,
    pub table: TableRef,
    pub cascade: bool,
}

// ═══════════════════════════════════════════════════════════════════════
// Data types
// ═══════════════════════════════════════════════════════════════════════

/// Canonical SQLGlot data-type kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DataTypeKind {
    Array,
    #[serde(rename = "AGGREGATEFUNCTION")]
    AggregateFunction,
    #[serde(rename = "SIMPLEAGGREGATEFUNCTION")]
    SimpleAggregateFunction,
    #[serde(rename = "BIGDECIMAL")]
    BigDecimal,
    #[serde(rename = "BIGINT")]
    BigInt,
    #[serde(rename = "BIGNUM")]
    BigNum,
    #[serde(rename = "BIGSERIAL")]
    BigSerial,
    Binary,
    Bit,
    Blob,
    Boolean,
    #[serde(rename = "BPCHAR")]
    BpChar,
    Char,
    CharacterSet,
    Date,
    Date32,
    #[serde(rename = "DATEMULTIRANGE")]
    DateMultiRange,
    #[serde(rename = "DATERANGE")]
    DateRange,
    #[serde(rename = "DATETIME")]
    DateTime,
    #[serde(rename = "DATETIME2")]
    DateTime2,
    #[serde(rename = "DATETIME64")]
    DateTime64,
    Decimal,
    Decimal32,
    Decimal64,
    Decimal128,
    Decimal256,
    #[serde(rename = "DECFLOAT")]
    DecFloat,
    Double,
    Dynamic,
    Enum,
    Enum8,
    Enum16,
    File,
    #[serde(rename = "FIXEDSTRING")]
    FixedString,
    Float,
    Geography,
    #[serde(rename = "GEOGRAPHYPOINT")]
    GeographyPoint,
    Geometry,
    Point,
    Ring,
    #[serde(rename = "LINESTRING")]
    LineString,
    #[serde(rename = "MULTILINESTRING")]
    MultiLineString,
    Polygon,
    #[serde(rename = "MULTIPOLYGON")]
    MultiPolygon,
    #[serde(rename = "HLLSKETCH")]
    HllSketch,
    #[serde(rename = "HSTORE")]
    HStore,
    Image,
    Inet,
    Int,
    Int128,
    Int256,
    #[serde(rename = "INT4MULTIRANGE")]
    Int4MultiRange,
    #[serde(rename = "INT4RANGE")]
    Int4Range,
    #[serde(rename = "INT8MULTIRANGE")]
    Int8MultiRange,
    #[serde(rename = "INT8RANGE")]
    Int8Range,
    Interval,
    #[serde(rename = "IPADDRESS")]
    IpAddress,
    #[serde(rename = "IPPREFIX")]
    IpPrefix,
    Ipv4,
    Ipv6,
    Json,
    Jsonb,
    List,
    #[serde(rename = "LONGBLOB")]
    LongBlob,
    #[serde(rename = "LONGTEXT")]
    LongText,
    #[serde(rename = "LOWCARDINALITY")]
    LowCardinality,
    Map,
    #[serde(rename = "MEDIUMBLOB")]
    MediumBlob,
    #[serde(rename = "MEDIUMINT")]
    MediumInt,
    #[serde(rename = "MEDIUMTEXT")]
    MediumText,
    Money,
    Name,
    #[serde(rename = "NCHAR")]
    NChar,
    Nested,
    Nothing,
    Null,
    #[serde(rename = "NUMMULTIRANGE")]
    NumMultiRange,
    #[serde(rename = "NUMRANGE")]
    NumRange,
    Nvarchar,
    Object,
    Range,
    #[serde(rename = "ROWVERSION")]
    RowVersion,
    Serial,
    Set,
    #[serde(rename = "SMALLDATETIME")]
    SmallDateTime,
    #[serde(rename = "SMALLINT")]
    SmallInt,
    #[serde(rename = "SMALLMONEY")]
    SmallMoney,
    #[serde(rename = "SMALLSERIAL")]
    SmallSerial,
    Struct,
    Super,
    Text,
    #[serde(rename = "TINYBLOB")]
    TinyBlob,
    #[serde(rename = "TINYTEXT")]
    TinyText,
    Time,
    #[serde(rename = "TIMETZ")]
    TimeTz,
    TimeNs,
    Timestamp,
    #[serde(rename = "TIMESTAMPNTZ")]
    TimestampNtz,
    #[serde(rename = "TIMESTAMPLTZ")]
    TimestampLtz,
    #[serde(rename = "TIMESTAMPTZ")]
    TimestampTz,
    TimestampS,
    TimestampMs,
    TimestampNs,
    #[serde(rename = "TINYINT")]
    TinyInt,
    #[serde(rename = "TSMULTIRANGE")]
    TsMultiRange,
    #[serde(rename = "TSRANGE")]
    TsRange,
    #[serde(rename = "TSTZMULTIRANGE")]
    TstzMultiRange,
    #[serde(rename = "TSTZRANGE")]
    TstzRange,
    #[serde(rename = "UBIGINT")]
    UBigInt,
    #[serde(rename = "UINT")]
    UInt,
    #[serde(rename = "UINT128")]
    UInt128,
    #[serde(rename = "UINT256")]
    UInt256,
    #[serde(rename = "UMEDIUMINT")]
    UMediumInt,
    #[serde(rename = "UDECIMAL")]
    UDecimal,
    #[serde(rename = "UDOUBLE")]
    UDouble,
    Union,
    Unknown,
    #[serde(rename = "USERDEFINED")]
    UserDefined,
    #[serde(rename = "USMALLINT")]
    USmallInt,
    #[serde(rename = "UTINYINT")]
    UTinyInt,
    Uuid,
    Varbinary,
    Varchar,
    Variant,
    Vector,
    Xml,
    Year,
    #[serde(rename = "TDIGEST")]
    TDigest,
}

/// SQL data types. Significantly expanded to match sqlglot's DataType.Type enum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataType {
    // Numeric
    TinyInt,
    SmallInt,
    Int,
    BigInt,
    Float,
    Double,
    Decimal {
        precision: Option<u32>,
        scale: Option<u32>,
    },
    Numeric {
        precision: Option<u32>,
        scale: Option<u32>,
    },
    Real,

    // String
    Varchar(Option<u32>),
    Char(Option<u32>),
    Text,
    String,
    Binary(Option<u32>),
    Varbinary(Option<u32>),
    /// National fixed-length character type: `NCHAR(n)`. T-SQL `NCHAR` has no
    /// `MAX` form, so a plain length is exact.
    NChar(Option<u32>),
    /// National variable-length character type: `NVARCHAR(n)`.
    NVarchar(Option<u32>),
    /// `VARCHAR(MAX)` — a large-object string, distinct from bare `VARCHAR`
    /// (`Varchar(None)`) which carries no explicit length.
    VarcharMax,
    /// `NVARCHAR(MAX)` — a national large-object string.
    NvarcharMax,
    /// Oracle variable-length string: `VARCHAR2(n)`. Oracle's canonical string
    /// type; distinct from [`DataType::Varchar`] so the transpiler can preserve
    /// the length and round-trip Oracle. A `CAST` to a bare `VARCHAR2` (no
    /// length) is invalid Oracle SQL (ORA-00906), so the length must never be
    /// dropped.
    Varchar2(Option<u32>),
    /// Oracle national variable-length string: `NVARCHAR2(n)`.
    NVarchar2(Option<u32>),

    // Boolean
    Boolean,

    // Date/Time
    Date,
    Time {
        precision: Option<u32>,
    },
    Timestamp {
        precision: Option<u32>,
        with_tz: bool,
    },
    Interval,
    DateTime,

    // Binary
    Blob,
    Bytea,
    Bytes,

    // JSON
    Json,
    Jsonb,

    // UUID
    Uuid,

    // Complex types
    Array(Option<Box<DataType>>),
    Map {
        key: Box<DataType>,
        value: Box<DataType>,
    },
    Struct(Vec<(String, DataType)>),
    Tuple(Vec<DataType>),

    // Special
    Null,
    Unknown(String),
    Variant,
    Object,
    Xml,
    Inet,
    Cidr,
    Macaddr,
    Bit(Option<u32>),
    Money,
    Serial,
    BigSerial,
    SmallSerial,
    Regclass,
    Regtype,
    Hstore,
    Geography,
    Geometry,
    Super,

    Dialect {
        kind: DataTypeKind,
        sql: String,
    },

    UserDefined(String),
}

impl DataType {
    #[must_use]
    pub fn kind(&self) -> DataTypeKind {
        match self {
            Self::TinyInt => DataTypeKind::TinyInt,
            Self::SmallInt => DataTypeKind::SmallInt,
            Self::SmallSerial => DataTypeKind::SmallSerial,
            Self::Int => DataTypeKind::Int,
            Self::Serial => DataTypeKind::Serial,
            Self::BigInt => DataTypeKind::BigInt,
            Self::BigSerial => DataTypeKind::BigSerial,
            Self::Float | Self::Real => DataTypeKind::Float,
            Self::Double => DataTypeKind::Double,
            Self::Decimal { .. } | Self::Numeric { .. } => DataTypeKind::Decimal,
            Self::Varchar(_) | Self::VarcharMax | Self::Varchar2(_) => DataTypeKind::Varchar,
            Self::Char(_) => DataTypeKind::Char,
            Self::Text | Self::String => DataTypeKind::Text,
            Self::Binary(_) | Self::Bytes => DataTypeKind::Binary,
            Self::Varbinary(_) | Self::Bytea => DataTypeKind::Varbinary,
            Self::Blob => DataTypeKind::Blob,
            Self::NChar(_) => DataTypeKind::NChar,
            Self::NVarchar(_) | Self::NvarcharMax | Self::NVarchar2(_) => DataTypeKind::Nvarchar,
            Self::Boolean => DataTypeKind::Boolean,
            Self::Date => DataTypeKind::Date,
            Self::Time { .. } => DataTypeKind::Time,
            Self::Timestamp { with_tz: true, .. } => DataTypeKind::TimestampTz,
            Self::Timestamp { with_tz: false, .. } => DataTypeKind::Timestamp,
            Self::Interval => DataTypeKind::Interval,
            Self::DateTime => DataTypeKind::DateTime,
            Self::Json => DataTypeKind::Json,
            Self::Jsonb => DataTypeKind::Jsonb,
            Self::Uuid => DataTypeKind::Uuid,
            Self::Array(_) => DataTypeKind::Array,
            Self::Map { .. } => DataTypeKind::Map,
            Self::Struct(_) | Self::Tuple(_) => DataTypeKind::Struct,
            Self::Null => DataTypeKind::Null,
            Self::Unknown(_) => DataTypeKind::Unknown,
            Self::Variant => DataTypeKind::Variant,
            Self::Object => DataTypeKind::Object,
            Self::Xml => DataTypeKind::Xml,
            Self::Inet | Self::Cidr => DataTypeKind::Inet,
            Self::Macaddr => DataTypeKind::UserDefined,
            Self::Bit(_) => DataTypeKind::Bit,
            Self::Money => DataTypeKind::Money,
            Self::Regclass | Self::Regtype => DataTypeKind::UserDefined,
            Self::Hstore => DataTypeKind::HStore,
            Self::Geography => DataTypeKind::Geography,
            Self::Geometry => DataTypeKind::Geometry,
            Self::Super => DataTypeKind::Super,
            Self::Dialect { kind, .. } => *kind,
            Self::UserDefined(_) => DataTypeKind::UserDefined,
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Expression tree traversal helpers
// ═══════════════════════════════════════════════════════════════════════

impl Expr {
    /// Recursively walk this expression tree, calling `visitor` on each node.
    /// If `visitor` returns `false`, children of that node are not visited.
    pub fn walk<F>(&self, visitor: &mut F)
    where
        F: FnMut(&Expr) -> bool,
    {
        if !visitor(self) {
            return;
        }
        match self {
            Expr::BinaryOp { left, right, .. } => {
                left.walk(visitor);
                right.walk(visitor);
            }
            Expr::UnaryOp { expr, .. } => expr.walk(visitor),
            Expr::Function { args, filter, .. } => {
                for arg in args {
                    arg.walk(visitor);
                }
                if let Some(f) = filter {
                    f.walk(visitor);
                }
            }
            Expr::Between {
                expr, low, high, ..
            } => {
                expr.walk(visitor);
                low.walk(visitor);
                high.walk(visitor);
            }
            Expr::InList { expr, list, .. } => {
                expr.walk(visitor);
                for item in list {
                    item.walk(visitor);
                }
            }
            Expr::InSubquery { expr, .. } => {
                expr.walk(visitor);
            }
            Expr::IsNull { expr, .. } => expr.walk(visitor),
            Expr::IsBool { expr, .. } => expr.walk(visitor),
            Expr::AnyOp { expr, right, .. } | Expr::AllOp { expr, right, .. } => {
                expr.walk(visitor);
                right.walk(visitor);
            }
            Expr::Like { expr, pattern, .. }
            | Expr::ILike { expr, pattern, .. }
            | Expr::SimilarTo { expr, pattern, .. } => {
                expr.walk(visitor);
                pattern.walk(visitor);
            }
            Expr::Case {
                operand,
                when_clauses,
                else_clause,
            } => {
                if let Some(op) = operand {
                    op.walk(visitor);
                }
                for (cond, result) in when_clauses {
                    cond.walk(visitor);
                    result.walk(visitor);
                }
                if let Some(el) = else_clause {
                    el.walk(visitor);
                }
            }
            Expr::Nested(inner) => inner.walk(visitor),
            Expr::Cast { expr, .. } | Expr::TryCast { expr, .. } => expr.walk(visitor),
            Expr::Extract { expr, .. } => expr.walk(visitor),
            Expr::Interval { value, .. } => value.walk(visitor),
            Expr::ArrayLiteral(items) | Expr::Tuple(items) | Expr::Coalesce(items) => {
                for item in items {
                    item.walk(visitor);
                }
            }
            Expr::If {
                condition,
                true_val,
                false_val,
            } => {
                condition.walk(visitor);
                true_val.walk(visitor);
                if let Some(fv) = false_val {
                    fv.walk(visitor);
                }
            }
            Expr::NullIf { expr, r#else } => {
                expr.walk(visitor);
                r#else.walk(visitor);
            }
            Expr::Collate { expr, .. } => expr.walk(visitor),
            Expr::AtTimeZone { expr, zone } => {
                expr.walk(visitor);
                zone.walk(visitor);
            }
            Expr::Alias { expr, .. } => expr.walk(visitor),
            Expr::ArrayIndex { expr, index } => {
                expr.walk(visitor);
                index.walk(visitor);
            }
            Expr::JsonAccess { expr, path, .. } => {
                expr.walk(visitor);
                path.walk(visitor);
            }
            Expr::Lambda { body, .. } => body.walk(visitor),
            Expr::TypedFunction { func, filter, .. } => {
                func.walk_children(visitor);
                if let Some(f) = filter {
                    f.walk(visitor);
                }
            }
            Expr::Cube { exprs } | Expr::Rollup { exprs } => {
                for item in exprs {
                    item.walk(visitor);
                }
            }
            Expr::GroupingSets { sets } => {
                for item in sets {
                    item.walk(visitor);
                }
            }
            Expr::Commented { expr, .. } => expr.walk(visitor),
            // Leaf nodes
            Expr::Column { .. }
            | Expr::Number(_)
            | Expr::StringLiteral(_)
            | Expr::NationalStringLiteral(_)
            | Expr::Boolean(_)
            | Expr::Null
            | Expr::Wildcard
            | Expr::Star
            | Expr::Parameter(_)
            | Expr::TypeExpr(_)
            | Expr::QualifiedWildcard { .. }
            | Expr::Default
            | Expr::Subquery(_)
            | Expr::Exists { .. } => {}
        }
    }

    /// Find the first expression matching the predicate.
    #[must_use]
    pub fn find<F>(&self, predicate: &F) -> Option<&Expr>
    where
        F: Fn(&Expr) -> bool,
    {
        let mut result = None;
        self.walk(&mut |expr| {
            if result.is_some() {
                return false;
            }
            if predicate(expr) {
                result = Some(expr as *const Expr);
                false
            } else {
                true
            }
        });
        // SAFETY: the pointer is valid as long as self is alive
        result.map(|p| unsafe { &*p })
    }

    /// Find all expressions matching the predicate.
    #[must_use]
    pub fn find_all<F>(&self, predicate: &F) -> Vec<&Expr>
    where
        F: Fn(&Expr) -> bool,
    {
        let mut results: Vec<*const Expr> = Vec::new();
        self.walk(&mut |expr| {
            if predicate(expr) {
                results.push(expr as *const Expr);
            }
            true
        });
        results.into_iter().map(|p| unsafe { &*p }).collect()
    }

    /// Transform this expression tree by applying a function bottom-up to each node.
    /// The function can return a new expression to replace the current one.
    #[must_use]
    pub fn transform<F>(self, func: &F) -> Expr
    where
        F: Fn(Expr) -> Expr,
    {
        func(self.transform_children_shallow(&|e| e.transform(func)))
    }

    /// Map the direct expression children covered by `transform`, without recursion.
    pub(crate) fn transform_children_shallow(self, func: &dyn Fn(Expr) -> Expr) -> Expr {
        match self {
            Expr::BinaryOp { left, op, right } => Expr::BinaryOp {
                left: Box::new(func(*left)),
                op,
                right: Box::new(func(*right)),
            },
            Expr::UnaryOp { op, expr } => Expr::UnaryOp {
                op,
                expr: Box::new(func(*expr)),
            },
            Expr::Function {
                name,
                args,
                distinct,
                filter,
                over,
                order_by,
                within_group,
            } => Expr::Function {
                name,
                args: args.into_iter().map(func).collect(),
                distinct,
                filter: filter.map(|f| Box::new(func(*f))),
                over,
                order_by,
                within_group,
            },
            Expr::Nested(inner) => Expr::Nested(Box::new(func(*inner))),
            Expr::Cast { expr, data_type } => Expr::Cast {
                expr: Box::new(func(*expr)),
                data_type,
            },
            Expr::Between {
                expr,
                low,
                high,
                negated,
            } => Expr::Between {
                expr: Box::new(func(*expr)),
                low: Box::new(func(*low)),
                high: Box::new(func(*high)),
                negated,
            },
            Expr::Case {
                operand,
                when_clauses,
                else_clause,
            } => Expr::Case {
                operand: operand.map(|o| Box::new(func(*o))),
                when_clauses: when_clauses
                    .into_iter()
                    .map(|(c, r)| (func(c), func(r)))
                    .collect(),
                else_clause: else_clause.map(|e| Box::new(func(*e))),
            },
            Expr::IsBool {
                expr,
                value,
                negated,
            } => Expr::IsBool {
                expr: Box::new(func(*expr)),
                value,
                negated,
            },
            Expr::AnyOp { expr, op, right } => Expr::AnyOp {
                expr: Box::new(func(*expr)),
                op,
                right: Box::new(func(*right)),
            },
            Expr::AllOp { expr, op, right } => Expr::AllOp {
                expr: Box::new(func(*expr)),
                op,
                right: Box::new(func(*right)),
            },
            Expr::TypedFunction {
                func: tf,
                filter,
                over,
            } => Expr::TypedFunction {
                func: tf.transform_children_shallow(func),
                filter: filter.map(|f| Box::new(func(*f))),
                over,
            },
            Expr::InList {
                expr,
                list,
                negated,
            } => Expr::InList {
                expr: Box::new(func(*expr)),
                list: list.into_iter().map(func).collect(),
                negated,
            },
            Expr::InSubquery {
                expr,
                subquery,
                negated,
            } => Expr::InSubquery {
                expr: Box::new(func(*expr)),
                subquery, // Statement — not transformable via Expr func
                negated,
            },
            Expr::IsNull { expr, negated } => Expr::IsNull {
                expr: Box::new(func(*expr)),
                negated,
            },
            Expr::Like {
                expr,
                pattern,
                negated,
                escape,
            } => Expr::Like {
                expr: Box::new(func(*expr)),
                pattern: Box::new(func(*pattern)),
                negated,
                escape: escape.map(|e| Box::new(func(*e))),
            },
            Expr::ILike {
                expr,
                pattern,
                negated,
                escape,
            } => Expr::ILike {
                expr: Box::new(func(*expr)),
                pattern: Box::new(func(*pattern)),
                negated,
                escape: escape.map(|e| Box::new(func(*e))),
            },
            Expr::TryCast { expr, data_type } => Expr::TryCast {
                expr: Box::new(func(*expr)),
                data_type,
            },
            Expr::Extract { field, expr } => Expr::Extract {
                field,
                expr: Box::new(func(*expr)),
            },
            Expr::Interval { value, unit } => Expr::Interval {
                value: Box::new(func(*value)),
                unit,
            },
            Expr::ArrayLiteral(elems) => Expr::ArrayLiteral(elems.into_iter().map(func).collect()),
            Expr::Tuple(elems) => Expr::Tuple(elems.into_iter().map(func).collect()),
            Expr::Coalesce(elems) => Expr::Coalesce(elems.into_iter().map(func).collect()),
            Expr::If {
                condition,
                true_val,
                false_val,
            } => Expr::If {
                condition: Box::new(func(*condition)),
                true_val: Box::new(func(*true_val)),
                false_val: false_val.map(|f| Box::new(func(*f))),
            },
            Expr::NullIf { expr, r#else } => Expr::NullIf {
                expr: Box::new(func(*expr)),
                r#else: Box::new(func(*r#else)),
            },
            Expr::Collate { expr, collation } => Expr::Collate {
                expr: Box::new(func(*expr)),
                collation,
            },
            Expr::AtTimeZone { expr, zone } => Expr::AtTimeZone {
                expr: Box::new(func(*expr)),
                zone: Box::new(func(*zone)),
            },
            Expr::Alias { expr, name } => Expr::Alias {
                expr: Box::new(func(*expr)),
                name,
            },
            Expr::ArrayIndex { expr, index } => Expr::ArrayIndex {
                expr: Box::new(func(*expr)),
                index: Box::new(func(*index)),
            },
            Expr::JsonAccess {
                expr,
                path,
                as_text,
            } => Expr::JsonAccess {
                expr: Box::new(func(*expr)),
                path: Box::new(func(*path)),
                as_text,
            },
            Expr::Lambda { params, body } => Expr::Lambda {
                params,
                body: Box::new(func(*body)),
            },
            Expr::Cube { exprs } => Expr::Cube {
                exprs: exprs.into_iter().map(func).collect(),
            },
            Expr::Rollup { exprs } => Expr::Rollup {
                exprs: exprs.into_iter().map(func).collect(),
            },
            Expr::GroupingSets { sets } => Expr::GroupingSets {
                sets: sets.into_iter().map(func).collect(),
            },
            Expr::Commented { expr, comments } => Expr::Commented {
                expr: Box::new(func(*expr)),
                comments,
            },
            other => other,
        }
    }

    /// Check whether this expression is a column reference.
    #[must_use]
    pub fn is_column(&self) -> bool {
        matches!(self, Expr::Column { .. })
    }

    /// Check whether this expression is a literal value (number, string, bool, null).
    #[must_use]
    pub fn is_literal(&self) -> bool {
        matches!(
            self,
            Expr::Number(_)
                | Expr::StringLiteral(_)
                | Expr::NationalStringLiteral(_)
                | Expr::Boolean(_)
                | Expr::Null
        )
    }

    /// Get the SQL representation of this expression for display purposes.
    /// For full generation, use the Generator.
    #[must_use]
    pub fn sql(&self) -> String {
        use crate::generator::Generator;
        Generator::expr_to_sql(self)
    }
}

/// Helper: collect all column references from an expression.
#[must_use]
pub fn find_columns(expr: &Expr) -> Vec<&Expr> {
    expr.find_all(&|e| matches!(e, Expr::Column { .. }))
}

/// Helper: collect all table references from a statement.
#[must_use]
pub fn find_tables(statement: &Statement) -> Vec<&TableRef> {
    match statement {
        Statement::Select(sel) => {
            let mut tables = Vec::new();
            if let Some(from) = &sel.from {
                collect_table_refs_from_source(&from.source, &mut tables);
            }
            for join in &sel.joins {
                collect_table_refs_from_source(&join.table, &mut tables);
            }
            tables
        }
        Statement::Insert(ins) => vec![&ins.table],
        Statement::Update(upd) => {
            let mut tables = vec![&upd.table];
            if let Some(from) = &upd.from {
                collect_table_refs_from_source(&from.source, &mut tables);
            }
            for join in &upd.joins {
                collect_table_refs_from_source(&join.table, &mut tables);
            }
            tables
        }
        Statement::Delete(del) => vec![&del.table],
        Statement::CreateTable(ct) => vec![&ct.table],
        Statement::DropTable(dt) => vec![&dt.table],
        _ => vec![],
    }
}

fn collect_table_refs_from_source<'a>(source: &'a TableSource, tables: &mut Vec<&'a TableRef>) {
    match source {
        TableSource::Table(table_ref) => tables.push(table_ref),
        TableSource::Subquery { .. } => {}
        TableSource::TableFunction { .. } => {}
        TableSource::Lateral { source } => collect_table_refs_from_source(source, tables),
        TableSource::Pivot { source, .. } | TableSource::Unpivot { source, .. } => {
            collect_table_refs_from_source(source, tables);
        }
        TableSource::Unnest { .. } => {}
    }
}
