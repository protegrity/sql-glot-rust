# sqlglot-rust 0.11.3

Thanks to [@futu2](https://github.com/futu2) for the engine reproductions and fixes in [#43](https://github.com/protegrity/sql-glot-rust/pull/43).

- Parse `GROUPS` window frames, including `OVER (w GROUPS CURRENT ROW)`, without reserving `groups` as a column name. `GROUPS ... EXCLUDE` now returns an explicit parse error rather than emitting SQL that includes the excluded rows.
- Preserve the value and base of two-argument logarithms across dialects: PostgreSQL `LOG(2, 8)` translates to T-SQL, Fabric and BigQuery `LOG(8, 2)` and back. One-argument `LOG` is unchanged.
- Parenthesize expression bases for PostgreSQL and Redshift array subscripts without splitting chained indices. For example, generate `(ARRAY_AGG(a))[1][2]` while retaining `a[1][2]` for an array column.

No public AST fields or variants were added. For the regression cases and validation details, see [PR #43](https://github.com/protegrity/sql-glot-rust/pull/43).
