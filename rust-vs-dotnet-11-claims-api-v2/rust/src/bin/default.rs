//! The service the way the axum and sqlx documentation shows it: `Json` extractor, `PgPool` with its defaults.
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use claims::{created, invalid, valid, validate, ClaimRequest, INSERT};
use sqlx::postgres::{PgPool, PgPoolOptions};

async fn validate_claim(Json(claim): Json<ClaimRequest>) -> Response {
    match validate(&claim) {
        Ok(total) => valid(total),
        Err(errors) => invalid(errors),
    }
}

async fn create_claim(State(pool): State<PgPool>, Json(claim): Json<ClaimRequest>) -> Response {
    let total = match validate(&claim) {
        Ok(total) => total,
        Err(errors) => return invalid(errors),
    };
    let id: Result<i64, sqlx::Error> = sqlx::query_scalar(INSERT)
        .bind(&claim.policy_number)
        .bind(&claim.claimant_name)
        .bind(&claim.claimant_email)
        .bind(claim.incident_date)
        .bind(&claim.claim_type)
        .bind(&claim.description)
        .bind(total)
        .bind(sqlx::types::Json(&claim.items))
        .fetch_one(&pool)
        .await;
    match id {
        Ok(id) => created(id, total),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[tokio::main]
async fn main() {
    let pool = PgPoolOptions::new().max_connections(32).connect_lazy("postgres://bench@db/claims").unwrap();
    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/claims/validate", post(validate_claim))
        .route("/claims", post(create_claim))
        .with_state(pool);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
