//! sqlx round trip of `Timestamp` against a real Postgres. Skipped when `NOCT_TEST_DATABASE_URL`
//! is unset (example: `postgres://postgres@127.0.0.1:5432/postgres`).

use noct_core::Timestamp;
use sqlx::PgPool;

#[tokio::test]
async fn timestamptz_round_trip_and_arrays() {
    let Ok(url) = std::env::var("NOCT_TEST_DATABASE_URL") else {
        eprintln!("NOCT_TEST_DATABASE_URL not set: skipping");
        return;
    };
    let pool = PgPool::connect(&url).await.unwrap();
    let t: Timestamp = "2026-03-04T07:06:07.123456+02:00".parse().unwrap();

    let (back,): (Timestamp,) = sqlx::query_as("SELECT $1::timestamptz").bind(t).fetch_one(&pool).await.unwrap();
    assert_eq!(back, t);
    assert_eq!(back.to_rfc3339(), "2026-03-04T05:06:07.123456+00:00");

    let (none,): (Option<Timestamp>,) =
        sqlx::query_as("SELECT $1::timestamptz").bind(None::<Timestamp>).fetch_one(&pool).await.unwrap();
    assert_eq!(none, None);

    let (arr,): (Vec<Timestamp>,) =
        sqlx::query_as("SELECT $1::timestamptz[]").bind(vec![t, t]).fetch_one(&pool).await.unwrap();
    assert_eq!(arr, vec![t, t]);

    // A value produced by the server decodes to the same UTC instant.
    let (srv,): (Timestamp,) =
        sqlx::query_as("SELECT '2026-03-04 05:06:07.5+00'::timestamptz").fetch_one(&pool).await.unwrap();
    assert_eq!(srv.to_rfc3339(), "2026-03-04T05:06:07.500+00:00");
    pool.close().await;
}
