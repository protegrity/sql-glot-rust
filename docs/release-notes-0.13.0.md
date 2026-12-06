# sqlglot-rust 0.13.0

- [#53](https://github.com/protegrity/sql-glot-rust/pull/53): `POSITION` and
  `STRPOS` are written with each target's function and argument order
  (`LOCATE`, `INSTR`, `CHARINDEX`, `POSITION … IN`, `STRPOS`). SQLite gets
  `CURRENT_TIMESTAMP`, NULL-skipping `GREATEST`/`LEAST`, and `EXTRACT` through
  `STRFTIME`. Day-of-week and day-of-year numbering is consistent across
  targets.
- [#54](https://github.com/protegrity/sql-glot-rust/pull/54): The PostgreSQL
  family writes `CAST(…)` around operator operands, because `::` binds tighter
  than any operator. Spark and Databricks keep the time of day in timestamp
  arithmetic, and Hive refuses timestamp arithmetic it cannot represent.
- [#55](https://github.com/protegrity/sql-glot-rust/pull/55): Date formatting,
  parsing, and `DATE_TRUNC` use each target's own functions. Presto, Trino,
  and Athena now use MySQL-style format patterns. Checked transpilation
  refuses forms a target cannot express.
- [#56](https://github.com/protegrity/sql-glot-rust/pull/56): `NULLS FIRST` and
  `NULLS LAST` are emulated on MySQL and T-SQL with a leading `CASE` key.
  Checked transpilation refuses `FULL OUTER JOIN` on MySQL.
- [#58](https://github.com/protegrity/sql-glot-rust/pull/58): A trailing
  `ORDER BY`, `LIMIT`, `OFFSET`, or `FETCH` applies to the whole set operation,
  not its last branch. Set-operation chains are left-associative, and
  `INTERSECT` binds tighter than `UNION` and `EXCEPT`. An aggregate's inline
  `ORDER BY` is kept, and T-SQL `STRING_AGG` uses `WITHIN GROUP`.
- [#59](https://github.com/protegrity/sql-glot-rust/pull/59): `MINUS` parses as
  a set operator after a table or column, and Oracle output writes `EXCEPT`
  as `MINUS`.
- [#57](https://github.com/protegrity/sql-glot-rust/pull/57): The new
  `parse_expression(sql, dialect)` parses a standalone expression, such as a
  computed-column formula, and requires the whole input to be consumed.

## Upgrading from 0.12

The public types are unchanged, but some queries now parse to a different
AST:

- A set operation's trailing `ORDER BY`, `LIMIT`, and `OFFSET` are stored in
  `SetOperationStatement::order_by`, `limit`, and `offset`. In 0.12 they were
  stored on the last branch's `SelectStatement`.
- `A EXCEPT B EXCEPT C` is `(A EXCEPT B) EXCEPT C`. In 0.12 it was
  `A EXCEPT (B EXCEPT C)`. `INTERSECT` operands nest below `UNION` and
  `EXCEPT`.
- `STRING_AGG(a, ',' ORDER BY a)` and similar aggregates keep their inline
  `ORDER BY` in the `order_by` field of `Expr::Function`. In 0.12 it was
  dropped.

Update code and AST JSON consumers that read these clauses from the last
branch or assume right-nested chains.
