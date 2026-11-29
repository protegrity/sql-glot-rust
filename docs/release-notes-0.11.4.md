# sqlglot-rust 0.11.4

Nested typed functions such as `REPLACE` no longer cause exponential work
when transpiling between dialects. The quoting, dialect rewrite, and custom
plugin passes now visit each operand once per pass. Rewrites still reach
expressions inside those operands, including `CASE` branches.

For AST users, `TypedFunction::transform_children` still transforms operand
subtrees bottom-up. The new `transform_children_shallow` calls its callback
once per direct operand, for callers that manage their own recursion.

Thanks to [@futu2](https://github.com/futu2) for the report and measurements
in [#44](https://github.com/protegrity/sql-glot-rust/issues/44).
