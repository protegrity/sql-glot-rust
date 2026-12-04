# sqlglot-rust 0.12.0

- [#46](https://github.com/protegrity/sql-glot-rust/pull/46): Date and
  timestamp addition preserve the operand, offset, and unit. SQLite now keeps
  the time of day for timestamp addition and handles subtraction of negative
  intervals. Quoted interval units are no longer duplicated.
- [#47](https://github.com/protegrity/sql-glot-rust/pull/47): Date differences
  distinguish counting calendar boundaries from counting whole elapsed units.
  For example, crossing midnight by one second crosses a day boundary but
  does not add up to one elapsed day. Checked transpilation reports an error
  when the target cannot represent the requested difference.

## Upgrading from 0.11

The public `TypedFunction` enum has two new variants, `TimestampAdd` and
`TimestampDiff`. Update exhaustive Rust matches and AST JSON consumers to
handle both before upgrading. See the [AST reference](reference.md#datetime)
for their fields.
