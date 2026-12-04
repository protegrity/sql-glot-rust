#!/usr/bin/env python3
"""Execute transpiled date arithmetic; SQLite is required, server engines are optional."""
import argparse
import sqlite3
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="target/debug/sqlglot")
    parser.add_argument("--postgres", action="store_true", help="use psql with standard PG environment variables")
    parser.add_argument("--mysql", action="store_true", help="use mysql on localhost as root")
    args = parser.parse_args()
    targets = ["sqlite"] + (["postgres"] if args.postgres else []) + (["mysql"] if args.mysql else [])
    sqlite = sqlite3.connect(":memory:")
    midnight = "'2025-01-31 23:59:59', '2025-02-01 00:00:00'"
    second = "'2025-01-01 00:00:00', '2025-01-01 00:00:01'"
    for target in targets:
        cases = [
            ("tsql", f"DATEDIFF(dd, {midnight})", 1),
            ("mysql", f"TIMESTAMPDIFF(DAY, {midnight})", 0),
            ("tsql", f"DATEDIFF(MONTH, {midnight})", 1),
            ("tsql", "DATEDIFF(DAY, '1969-12-31', '1969-12-31 18:00:00')", 0),
            ("tsql", "DATEDIFF(QUARTER, '2024-01-01', '2025-01-01')", 4),
            ("tsql", "DATEDIFF(QUARTER, '2025-04-01', '2025-03-31')", -1),
            ("tsql", "DATEDIFF(WEEK, '2025-01-04', '2025-01-05')", 1),
            ("tsql", f"DATEDIFF(SECOND, {second})", 1),
            ("tsql", f"DATEDIFF(MILLISECOND, {second})", 1000),
            ("tsql", "DATEDIFF(SECOND, '1970-01-01 00:00:00.001', '1969-12-31 23:59:59.999')", -1),
            ("mysql", "TIMESTAMPDIFF(SECOND, '2025-01-01 00:00:01', '2025-01-01 00:00:00.100')", 0),
            ("tsql", "DATEDIFF(MONTH, NULL, '2025-01-01')", None),
        ]
        if target == "sqlite":
            cases.extend([
                ("mysql", "TIMESTAMPADD(HOUR, 3, TIMESTAMP '2024-01-31 23:30:00')", "2024-02-01 02:30:00"),
                ("mysql", "DATE_SUB('2024-01-31', INTERVAL -3 DAY)", "2024-02-03"),
                ("mysql", "DATE_SUB('2024-01-31', INTERVAL n DAY) FROM (SELECT -3 AS n) AS t", "2024-02-03"),
                ("duckdb", "DATE_ADD('2024-01-31', INTERVAL '3 DAY')", "2024-02-03"),
            ])
        else:
            cases.extend([
                ("tsql", f"DATEDIFF(MICROSECOND, {second})", 1000000),
                ("tsql", "DATEDIFF(MILLISECOND, '2025-01-01 00:00:00.000999', '2025-01-01 00:00:00.001000')", 1),
            ])
        for read, expr, expected in cases:
            sql = subprocess.check_output(
                [args.binary, "transpile", "--read", read, "--write", target],
                input="SELECT " + expr, text=True,
            ).strip()
            if target == "sqlite":
                actual = sqlite.execute(sql).fetchone()[0]
            else:
                cmd = (["psql", "-XAt", "-v", "ON_ERROR_STOP=1"] if target == "postgres"
                       else ["mysql", "--protocol=tcp", "--host=127.0.0.1", "--user=root", "--batch", "--skip-column-names"])
                raw = subprocess.check_output(cmd, input=sql + ";", text=True).strip()
                actual = None if raw in ("", "NULL") else int(raw)
            assert actual == expected, (read, target, expr, sql, expected, actual)
        print(f"{target}: {len(cases)} date arithmetic cases passed")


if __name__ == "__main__":
    main()
