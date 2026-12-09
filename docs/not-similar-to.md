# NOT SIMILAR TO comparisons (PSQ-4135)

`expression NOT SIMILAR TO pattern [ESCAPE character]` parses as a negated
`SimilarTo` expression, including inside AND/OR conditions. Its pattern and
escape survive parse/generate round trips. The generic NOT IN/LIKE/ILIKE/BETWEEN
branch consumes NOT only for those operators, allowing the existing SIMILAR TO
and REGEXP/RLIKE handlers to run. Malformed comparisons remain parse errors.

For T-SQL and Fabric, transpilation lowers literal `SIMILAR TO` patterns to
`LIKE` only when their pattern syntax can be preserved. `%` and `_` remain
wildcards. Regex constructs such as alternation or repetition, dynamic
patterns, and unsupported escapes return `UnsupportedDialectFeature`; they
are not approximated with broader wildcards.

Regression: `cargo test --test test_not_similar_to` (observed failing before the
parser change). Full validation: `cargo test --features cli --lib --tests`.
