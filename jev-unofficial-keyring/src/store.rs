//! The credential, in the tool's compartment.
//!
//! Two tables: the API key, and the runs made on it. The compartment
//! is the tool's of the scope `template`: the tool is one container
//! for every agent that declares its template, and runs for no one
//! agent, so it has no compartment of the scope `instance`, and its
//! template's is its alone.

use diverge_sdk::container_proxy::inside::{Client, Scope};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::OnceCell;

use crate::failure::Failure;

/// Every statement that readies the store, in order: each table made
/// where absent, so readying it again is nothing. The rules:
///
/// 1. **The API key is the newest row of its table.** Each key set is
///    a new row with a new id, and the rows before it are deleted:
///    see [`Store::set_api_key`]. So a key has an id, and what refers
///    to a key that was replaced refers to nothing.
/// 2. **A run is one row**, numbered by its `index`, of the key it
///    was made on. Its `status` is `success`,
///    `authorization_failure` or `usage_limited`, and a failure
///    states whether the run had gone some way first, `partial`, or
///    failed up front; a success states neither.
/// 3. **A key's runs go with it, for good**, by the reference:
///    setting the API key deletes the runs of the key it replaces.
const STATEMENTS: [&str; 3] = [
    "create table if not exists ts_api_keys (
        id bigserial primary key,
        api_key text not null
    )",
    "create table if not exists ts_runs (
        \"index\" bigserial primary key,
        api_key bigint not null references ts_api_keys (id) on delete cascade,
        at timestamptz not null default now(),
        status text not null check (status in ('success', 'authorization_failure', 'usage_limited')),
        partial boolean,
        check ((status = 'success') = (partial is null))
    )",
    "create index if not exists ts_runs_by_api_key on ts_runs (api_key, \"index\" desc)",
];

/// An API key set: its id.
const SET_API_KEY: &str = "insert into ts_api_keys (api_key) values ($1) returning id";

/// Every API key before the one of this id, deleted, and their runs
/// with them.
const FORGET_API_KEYS: &str = "delete from ts_api_keys where id < $1";

/// The API key: its id and itself. Rule 1.
const API_KEY: &str = "select id, api_key from ts_api_keys order by id desc limit 1";

/// The API key's runs, newest first: before the run `$1`, where one
/// is given; at most `$2` of them. The key is the one set now. Times
/// are RFC 3339, in UTC, to the second.
const RUNS: &str = "select \"index\", to_char(at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'), status, partial from ts_runs \
    where api_key = (select max(id) from ts_api_keys) and ($1::bigint is null or \"index\" < $1) \
    order by \"index\" desc limit $2";

/// One report on the API key `$1`: a run of it, where it is still
/// there. `$2` is the status and `$3` whether a failure was partial.
const REPORT: &str = "insert into ts_runs (api_key, status, partial) \
    select id, $2, $3 from ts_api_keys where id = $1 returning \"index\"";

/// One run, as it is listed.
pub struct Run {
    /// Its index.
    pub index: i64,
    /// When it began.
    pub at: String,
    /// How it ended: `success`, `authorization_failure` or
    /// `usage_limited`.
    pub status: String,
    /// For a failure, whether the run had gone some way first; none
    /// for a success.
    pub partial: Option<bool>,
}

/// The API key, as a run is handed it.
pub struct Credential {
    /// Its id.
    pub id: i64,
    /// The key itself.
    pub secret: String,
}

/// The pool, made on the first use that needs the database, with the
/// tables ensured. A failure leaves nothing behind, so the next use
/// tries again.
#[derive(Default)]
pub struct Store {
    pool: OnceCell<PgPool>,
}

impl Store {
    /// The pool, through the proxy's loopback pgwire.
    async fn pool(&self, client: &Client) -> Result<&PgPool, Failure> {
        self.pool
            .get_or_try_init(|| async {
                let pool = PgPoolOptions::new().max_connections(4).connect(&client.postgres_url(Scope::Template)).await?;
                for statement in STATEMENTS {
                    sqlx::query(statement).execute(&pool).await?;
                }
                Ok::<_, Failure>(pool)
            })
            .await
    }

    /// Set the API key, in place of any there was: a new row, and the
    /// rows before it deleted, with their runs, in one transaction.
    /// Two sets at once leave the later one's key: the key is the
    /// newest row, and the next set deletes whatever is before it.
    pub async fn set_api_key(&self, client: &Client, api_key: &str) -> Result<(), Failure> {
        let mut transaction = self.pool(client).await?.begin().await?;
        let (id,): (i64,) = sqlx::query_as(SET_API_KEY).bind(api_key).fetch_one(&mut *transaction).await?;
        sqlx::query(FORGET_API_KEYS).bind(id).execute(&mut *transaction).await?;
        transaction.commit().await?;
        Ok(())
    }

    /// The runs of the API key that is set now: newest first, before
    /// the run `before` where one is given, at most `limit` of them.
    pub async fn runs(&self, client: &Client, before: Option<i64>, limit: i64) -> Result<Vec<Run>, Failure> {
        let rows: Vec<(i64, String, String, Option<bool>)> = sqlx::query_as(RUNS).bind(before).bind(limit).fetch_all(self.pool(client).await?).await?;
        Ok(rows.into_iter().map(|(index, at, status, partial)| Run { index, at, status, partial }).collect())
    }

    /// What a run is to try: the API key, where one is set.
    pub async fn order(&self, client: &Client) -> Result<Option<Credential>, Failure> {
        let key: Option<(i64, String)> = sqlx::query_as(API_KEY).fetch_optional(self.pool(client).await?).await?;
        Ok(key.map(|(id, secret)| Credential { id, secret }))
    }

    /// Take one report on the API key `id`: a run recorded of it, and
    /// whether the key was still there.
    pub async fn report(&self, client: &Client, id: i64, status: &str, partial: Option<bool>) -> Result<bool, Failure> {
        let run: Option<(i64,)> = sqlx::query_as(REPORT).bind(id).bind(status).bind(partial).fetch_optional(self.pool(client).await?).await?;
        Ok(run.is_some())
    }
}
