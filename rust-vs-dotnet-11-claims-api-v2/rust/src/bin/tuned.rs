//! The same service after the changes an experienced Rust developer would try first. No `unsafe`, no hand-written JSON.
//! 1. mimalloc instead of the system allocator
//! 2. `serde_json::from_slice` on the body: the `Json` extractor also tracks the path of every field for its error messages
//! 3. tokio-postgres with a pool that does not ping: sqlx asks the database "are you there?" before and after every query
//! 4. TCP_NODELAY, which Kestrel sets by default
//! 5. LTO, one codegen unit and a CPU baseline of x86-64-v3 (see Cargo.toml and the Dockerfile)
use axum::{
    body::Bytes,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    serve::ListenerExt,
    Router,
};
use claims::{created, invalid, valid, validate, ClaimRequest, INSERT};
use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod};
use tokio_postgres::{types::Json, NoTls};

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn parse(headers: &HeaderMap, body: &[u8]) -> Result<ClaimRequest, Response> {
    let is_json = headers.get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json"));
    if !is_json {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
    }
    serde_json::from_slice(body).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()).into_response())
}

async fn validate_claim(headers: HeaderMap, body: Bytes) -> Response {
    let claim = match parse(&headers, &body) {
        Ok(claim) => claim,
        Err(response) => return response,
    };
    match validate(&claim) {
        Ok(total) => valid(total),
        Err(errors) => invalid(errors),
    }
}

async fn insert(pool: &Pool, claim: &ClaimRequest, total: i64) -> Result<i64, Box<dyn std::error::Error + Send + Sync>> {
    let client = pool.get().await?;
    let statement = client.prepare_cached(INSERT).await?;
    let row = client
        .query_one(
            &statement,
            &[
                &claim.policy_number,
                &claim.claimant_name,
                &claim.claimant_email,
                &claim.incident_date,
                &claim.claim_type,
                &claim.description,
                &total,
                &Json(&claim.items),
            ],
        )
        .await?;
    Ok(row.try_get(0)?)
}

async fn create_claim(State(pool): State<Pool>, headers: HeaderMap, body: Bytes) -> Response {
    let claim = match parse(&headers, &body) {
        Ok(claim) => claim,
        Err(response) => return response,
    };
    let total = match validate(&claim) {
        Ok(total) => total,
        Err(errors) => return invalid(errors),
    };
    match insert(&pool, &claim, total).await {
        Ok(id) => created(id, total),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[tokio::main]
async fn main() {
    let config = "host=db user=bench dbname=claims".parse().unwrap();
    let fast = ManagerConfig { recycling_method: RecyclingMethod::Fast };
    let pool = Pool::builder(Manager::from_config(config, NoTls, fast)).max_size(32).build().unwrap();
    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/claims/validate", post(validate_claim))
        .route("/claims", post(create_claim))
        .with_state(pool);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap().tap_io(|stream| {
        let _ = stream.set_nodelay(true);
    });
    axum::serve(listener, app).await.unwrap();
}
