# sqlglot-rust 0.13.2

[#64](https://github.com/protegrity/sql-glot-rust/pull/64) applies dialect
rewrites inside CTEs, derived tables, set-operation branches, and expression
subqueries. Clauses such as `JOIN ... ON` and `ORDER BY` no longer retain
source-dialect syntax just because of where an expression appears.

## Behavior changes

- When targeting T-SQL or Fabric, checked transpilation returns
  `UnsupportedDialectFeature` for `SIMILAR TO` patterns that cannot be
  represented by `LIKE`, rather than approximating their meaning.
- PostgreSQL `ILIKE` translation to those targets preserves literal brackets
  and escaped wildcards. Dynamic patterns or escapes are rejected rather than
  interpreted with different matching rules.
- PostgreSQL text `||` no longer treats a null operand as an empty string on
  those targets. This prevents a null join key from matching a non-null key.
  SQL Server versions before 2017 require `CONCAT_NULL_YIELDS_NULL ON`.
