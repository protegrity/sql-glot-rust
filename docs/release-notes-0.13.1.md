# sqlglot-rust 0.13.1

- [#61](https://github.com/protegrity/sql-glot-rust/pull/61): ClickHouse
  output translates `EXTRACT` of week, day of week, day of year, and epoch,
  which ClickHouse 24.8 has no native spelling for. ISO and Sunday-based
  weeks, weekday numbering, and fractional epoch seconds are preserved.
  `DATEDIFF` counts the same boundaries as the source dialect. MySQL's elapsed
  `TIMESTAMPDIFF` remains refused rather than returning a boundary count.
  String literals use consistent ClickHouse escaping, and differently cased
  user-defined functions keep their names.
- [#62](https://github.com/protegrity/sql-glot-rust/pull/62): `CAST` targets
  use each engine's own type names. MySQL and SingleStore cast integers and
  booleans to `SIGNED`. SQLite casts to `INTEGER`, `REAL`, and `NUMERIC`.
  BigQuery uses `INT64`, `BOOL`, and `FLOAT64`. T-SQL casts doubles to `FLOAT`,
  and the PostgreSQL family to `DOUBLE PRECISION`. Column definitions keep the
  types each engine declares: SQLite keeps `BIGINT` and `BOOLEAN`, so a
  `BIGINT PRIMARY KEY` does not become an auto-assigned rowid alias.

## Behavior changes

The public API and AST are unchanged, but some generated SQL is different:

- Checked transpilation to BigQuery refuses a parameterized `DECIMAL` or
  `NUMERIC` cast, such as `CAST(x AS DECIMAL(10, 2))`, with
  `UnsupportedDialectFeature`. BigQuery does not accept parameterized cast
  targets, and dropping the parameters would change rounding and overflow.
  Unparameterized casts produce `CAST(x AS NUMERIC)`.
- SQLite writes `DECIMAL` and `NUMERIC` as `NUMERIC`, so large integers stay
  exact.
