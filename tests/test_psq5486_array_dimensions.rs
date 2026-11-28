use sqlglot_rust::{Dialect, generate, parse};

fn validate(sql: &str, expected: &str) {
    let ast = parse(sql, Dialect::Postgres).unwrap();
    assert_eq!(generate(&ast, Dialect::Postgres), expected);
}

#[test]
fn postgres_array_dimensions_and_cardinality_survive_regeneration() {
    for sql in [
        "SELECT ARRAY_LENGTH(ARRAY_AGG(customer_id), 1) FROM customers",
        "SELECT ARRAY_LENGTH(STRING_TO_ARRAY(customer_id, '-'), 1) FROM customers",
        "SELECT ARRAY_LENGTH(ARRAY['a', 'b'], 1) FROM customers",
        "SELECT ARRAY_LENGTH(matrix, 2) FROM customers",
        "SELECT ARRAY_LENGTH(matrix, dimension) FROM customers",
        "SELECT CARDINALITY(ARRAY_AGG(customer_id)) FROM customers",
        "SELECT CARDINALITY(ARRAY[]) FROM customers",
        "SELECT CARDINALITY(matrix) FROM customers",
    ] {
        let ast = parse(sql, Dialect::Postgres).unwrap();
        assert_eq!(generate(&ast, Dialect::Postgres), sql);
    }
}

#[test]
fn unrecognized_array_arities_are_not_silently_truncated() {
    for sql in [
        "SELECT CARDINALITY(arr, 2) FROM t",
        "SELECT ARRAY_SIZE(arr, 2) FROM t",
        "SELECT ARRAY_LENGTH(arr, 1, 2) FROM t",
    ] {
        assert_eq!(
            generate(&parse(sql, Dialect::Postgres).unwrap(), Dialect::Postgres),
            sql
        );
    }
}

#[test]
fn postgres_subscripts_parenthesise_a_non_column_base() {
    validate(
        "SELECT ARRAY_AGG(id)[2] FROM t",
        "SELECT (ARRAY_AGG(id))[2] FROM t",
    );
    // A column base needs none, and DuckDB keeps the bare form.
    validate("SELECT xs[2] FROM t", "SELECT xs[2] FROM t");
    assert_eq!(
        generate(
            &parse("SELECT list(id)[2] FROM t", Dialect::DuckDb).unwrap(),
            Dialect::DuckDb
        ),
        "SELECT LIST(id)[2] FROM t"
    );
}

#[test]
fn postgres_chained_subscripts_stay_together() {
    validate("SELECT a[1][2] FROM t", "SELECT a[1][2] FROM t");
    validate(
        "SELECT ARRAY_AGG(a)[1][2] FROM t",
        "SELECT (ARRAY_AGG(a))[1][2] FROM t",
    );
}

#[test]
#[ignore = "requires psql connected to PostgreSQL via the standard PG environment variables"]
fn postgres_chained_subscripts_return_the_selected_element() {
    let sql = "WITH t AS (SELECT CAST('{{10,20},{30,40}}' AS INT[]) AS a) SELECT a[1][2] FROM t";
    let generated = generate(&parse(sql, Dialect::Postgres).unwrap(), Dialect::Postgres);
    let result = std::process::Command::new("psql")
        .args(["-XAtw", "-v", "ON_ERROR_STOP=1", "-c", &generated])
        .output()
        .expect("run psql");
    assert!(
        result.status.success(),
        "{generated}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(String::from_utf8(result.stdout).unwrap().trim(), "20");
}
