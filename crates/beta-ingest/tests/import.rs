//! Tests with a database. Run them with `npm run test:db`.

use sqlx::PgPool;

const TABLES: [&str; 5] = [
    "import_run",
    "osm_object",
    "osm_member",
    "climbing_id",
    "source_link",
];

async fn count(pool: &PgPool, table: &str) -> i64 {
    let query = format!("SELECT count(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_migration_creates_empty_tables(pool: PgPool) {
    for table in TABLES {
        assert_eq!(count(&pool, table).await, 0, "{table}");
    }
}
