use crate::dialects::Dialect;

fn micros(unit: &str) -> Option<i64> {
    Some(match unit {
        "MICROSECOND" => 1,
        "MILLISECOND" => 1_000,
        "SECOND" => 1_000_000,
        "MINUTE" => 60_000_000,
        "HOUR" => 3_600_000_000,
        "DAY" => 86_400_000_000,
        "WEEK" => 604_800_000_000,
        _ => return None,
    })
}

fn postgres(unit: &str, start: &str, end: &str, elapsed: bool) -> Option<String> {
    let sunday_week = unit == "WEEK";
    let unit = if unit == "ISOWEEK" { "WEEK" } else { unit };
    if unit == "DAY" && !elapsed {
        return Some(format!("(CAST({end} AS DATE) - CAST({start} AS DATE))"));
    }
    let timestamp = |x: &str| {
        let ts = format!("CAST({x} AS TIMESTAMP)");
        if elapsed {
            ts
        } else if sunday_week {
            // PostgreSQL truncates to Monday; T-SQL counts Sundays.
            format!("DATE_TRUNC('week', {ts} + INTERVAL '1 day')")
        } else {
            format!("DATE_TRUNC('{unit}', {ts})")
        }
    };
    let (a, b) = (timestamp(start), timestamp(end));
    if let Some(scale) = micros(unit) {
        let seconds = format!("EXTRACT(EPOCH FROM ({b} - {a}))");
        let count = if scale < 1_000_000 {
            format!("{seconds} * {}", 1_000_000 / scale)
        } else if scale > 1_000_000 {
            format!("{seconds} / {}", scale / 1_000_000)
        } else {
            seconds
        };
        // A numeric-to-bigint cast rounds in PostgreSQL.
        return Some(format!("CAST(TRUNC({count}) AS BIGINT)"));
    }
    let months = match unit {
        "MONTH" => 1,
        "QUARTER" => 3,
        "YEAR" => 12,
        _ => return None,
    };
    Some(format!(
        "(SELECT CAST(EXTRACT(YEAR FROM d) * 12 + EXTRACT(MONTH FROM d) AS BIGINT) / {months} FROM (VALUES (AGE({b}, {a}))) AS date_diff(d))"
    ))
}

fn sqlite(unit: &str, start: &str, end: &str, elapsed: bool) -> Option<String> {
    if matches!(unit, "MONTH" | "QUARTER" | "YEAR") {
        // Use the calendar fields, not an average number of days in a month.
        // Bind each operand once, including positional parameters.
        let month = |x: &str| {
            format!(
                "(CAST(SUBSTR({x}, 1, 4) AS INTEGER) * 12 + CAST(SUBSTR({x}, 6, 2) AS INTEGER) - 1)"
            )
        };
        let stride = match unit {
            "YEAR" => 12,
            "QUARTER" => 3,
            _ => 1,
        };
        let (a, b) = (month("s"), month("e"));
        let count = if elapsed {
            format!(
                "(({b} - {a}) - (e > s AND SUBSTR(e, 9) < SUBSTR(s, 9)) + (e < s AND SUBSTR(e, 9) > SUBSTR(s, 9))) / {stride}"
            )
        } else {
            format!("{b} / {stride} - {a} / {stride}")
        };
        return Some(format!(
            "(SELECT {count} FROM (SELECT STRFTIME('%Y-%m-%d %H:%M:%f', {start}) AS s, STRFTIME('%Y-%m-%d %H:%M:%f', {end}) AS e))"
        ));
    }
    let scale = micros(unit)? / 1_000;
    if scale == 0 {
        return None; // SQLite's date functions have millisecond resolution.
    }
    if !elapsed {
        let format = match unit {
            "DAY" => Some("%Y-%m-%d"),
            "HOUR" => Some("%Y-%m-%d %H:00:00"),
            "MINUTE" => Some("%Y-%m-%d %H:%M:00"),
            _ => None,
        };
        if let Some(fmt) = format {
            let seconds = scale / 1_000;
            return Some(format!(
                "((UNIXEPOCH(STRFTIME('{fmt}', {end})) - UNIXEPOCH(STRFTIME('{fmt}', {start}))) / {seconds})"
            ));
        }
        if unit == "WEEK" {
            return Some(format!(
                "CAST((JULIANDAY(DATE({end}, 'weekday 6')) - JULIANDAY(DATE({start}, 'weekday 6'))) / 7 AS INTEGER)"
            ));
        }
        if unit == "SECOND" {
            return Some(format!("(UNIXEPOCH({end}) - UNIXEPOCH({start}))"));
        }
    }
    // Julian-day subtraction is floating point. Round to the engine's native
    // millisecond tick *before* doing signed integer division.
    Some(format!(
        "(CAST(ROUND((JULIANDAY({end}) - JULIANDAY({start})) * 86400000) AS INTEGER) / {scale})"
    ))
}

pub(super) fn render(
    target: Dialect,
    unit: &str,
    start: &str,
    end: &str,
    elapsed: bool,
) -> Option<String> {
    use Dialect::*;
    if unit == "ISOWEEK" && !elapsed {
        return match target {
            ClickHouse => Some(format!("dateDiff(WEEK, {start}, {end})")),
            BigQuery => Some(format!(
                "DATE_DIFF(CAST({end} AS DATE), CAST({start} AS DATE), ISOWEEK)"
            )),
            Postgres | Materialize | RisingWave => postgres(unit, start, end, false),
            Tsql | Fabric => Some(format!(
                "DATEDIFF(WEEK, DATEADD(DAY, -1, {start}), DATEADD(DAY, -1, {end}))"
            )),
            _ => None,
        };
    }
    if micros(unit).is_none() && !matches!(unit, "YEAR" | "QUARTER" | "MONTH" | "NANOSECOND") {
        return None;
    }
    let subday = micros(unit).is_some_and(|n| n < 86_400_000_000);
    Some(match target {
        Ansi => {
            let name = if elapsed { "TIMESTAMPDIFF" } else { "DATEDIFF" };
            format!("{name}({unit}, {start}, {end})")
        }
        Tsql | Fabric | Snowflake | Redshift if !elapsed => {
            if target == Redshift && unit == "NANOSECOND" {
                return None;
            }
            format!("DATEDIFF({unit}, {start}, {end})")
        }
        Tsql | Fabric | Redshift | Snowflake => {
            let scale = micros(unit)?;
            let name = if matches!(target, Tsql | Fabric) {
                "DATEDIFF_BIG"
            } else {
                "DATEDIFF"
            };
            if target == Snowflake {
                format!("TRUNC({name}(MICROSECOND, {start}, {end}) / {scale})")
            } else {
                format!("({name}(MICROSECOND, {start}, {end}) / {scale})")
            }
        }
        Postgres | Materialize | RisingWave => return postgres(unit, start, end, elapsed),
        Sqlite => return sqlite(unit, start, end, elapsed),
        Mysql | SingleStore | Doris | StarRocks if unit != "NANOSECOND" => {
            if elapsed {
                if unit == "MILLISECOND" {
                    format!("(TIMESTAMPDIFF(MICROSECOND, {start}, {end}) DIV 1000)")
                } else {
                    format!("TIMESTAMPDIFF({unit}, {start}, {end})")
                }
            } else if unit == "DAY" {
                format!("DATEDIFF({end}, {start})")
            } else {
                // Counting whole units from the minimum DATETIME (the first
                // instant of a quarter) gives each endpoint its boundary index.
                let index = |x: &str| match unit {
                    "WEEK" => format!("FLOOR(DATEDIFF({x}, '1970-01-04') / 7)"),
                    "MILLISECOND" => {
                        format!("(TIMESTAMPDIFF(MICROSECOND, '1000-01-01', {x}) DIV 1000)")
                    }
                    _ => format!("TIMESTAMPDIFF({unit}, '1000-01-01', {x})"),
                };
                format!("({} - {})", index(end), index(start))
            }
        }
        // ClickHouse counts Mondays. Moving both dates forward one day makes
        // a Sunday cross that boundary; each source operand is evaluated once.
        ClickHouse if !elapsed && unit == "WEEK" => {
            format!("dateDiff(WEEK, addDays({start}, 1), addDays({end}, 1))")
        }
        ClickHouse if !elapsed => format!("dateDiff({unit}, {start}, {end})"),
        BigQuery if unit != "NANOSECOND" => {
            if elapsed {
                if !subday && unit != "DAY" {
                    return None;
                }
                format!("TIMESTAMP_DIFF({end}, {start}, {unit})")
            } else if subday {
                // A fixed origin at the lower end of BigQuery's TIMESTAMP
                // range makes each whole-unit difference a boundary index.
                let origin = "'0001-01-01 00:00:00'";
                format!(
                    "(TIMESTAMP_DIFF({end}, {origin}, {unit}) - TIMESTAMP_DIFF({start}, {origin}, {unit}))"
                )
            } else {
                format!("DATE_DIFF(CAST({end} AS DATE), CAST({start} AS DATE), {unit})")
            }
        }
        DuckDb if unit != "NANOSECOND" => {
            let name = if elapsed { "DATE_SUB" } else { "DATE_DIFF" };
            if !elapsed && unit == "WEEK" {
                format!(
                    "(DATE_DIFF('DAY', DATE_TRUNC('week', CAST({start} AS TIMESTAMP) + INTERVAL '1 day'), DATE_TRUNC('week', CAST({end} AS TIMESTAMP) + INTERVAL '1 day')) // 7)"
                )
            } else {
                format!("{name}('{unit}', {start}, {end})")
            }
        }
        Trino | Presto | Athena if !matches!(unit, "MICROSECOND" | "NANOSECOND") => {
            let endpoint = |x: &str| {
                if elapsed {
                    x.to_owned()
                } else if unit == "WEEK" {
                    format!("DATE_TRUNC('week', DATE_ADD('day', 1, {x}))")
                } else {
                    format!("DATE_TRUNC('{unit}', {x})")
                }
            };
            format!(
                "DATE_DIFF('{unit}', {}, {})",
                endpoint(start),
                endpoint(end)
            )
        }
        Hive | Spark | Databricks if !elapsed && unit == "DAY" => {
            format!("DATEDIFF({end}, {start})")
        }
        Spark | Databricks if elapsed && unit != "NANOSECOND" => {
            format!("TIMESTAMPDIFF({unit}, {start}, {end})")
        }
        _ => return None,
    })
}
