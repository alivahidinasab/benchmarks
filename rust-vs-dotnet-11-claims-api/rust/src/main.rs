use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::postgres::{PgPool, PgPoolOptions};

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClaimRequest {
    policy_number: Option<String>,
    claimant_name: Option<String>,
    claimant_email: Option<String>,
    incident_date: Option<NaiveDate>,
    #[serde(rename = "type")]
    claim_type: Option<String>,
    description: Option<String>,
    items: Option<Vec<ClaimItem>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClaimItem {
    category: Option<String>,
    description: Option<String>,
    #[serde(default)]
    quantity: i32,
    #[serde(default)]
    unit_price_cents: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClaimCreated {
    id: i64,
    total_cents: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ValidationResult {
    valid: bool,
    total_cents: i64,
    errors: Option<Vec<String>>,
}

const TYPES: [&str; 5] = ["water", "fire", "storm", "theft", "glass"];
const CATEGORIES: [&str; 4] = ["repair", "replacement", "assessment", "other"];
const MAX_TOTAL_CENTS: i64 = 50_000_000;

fn validate(c: &ClaimRequest) -> (Vec<String>, i64) {
    let mut errors = Vec::new();
    let mut total_cents = 0i64;

    if !is_policy_number(c.policy_number.as_deref()) {
        errors.push("policyNumber must be POL- followed by 8 digits".to_string());
    }
    match c.claimant_name.as_deref() {
        Some(n) if !n.trim().is_empty() && n.chars().count() <= 200 => {}
        _ => errors.push("claimantName is required, max 200 characters".to_string()),
    }
    if !is_email(c.claimant_email.as_deref()) {
        errors.push("claimantEmail is invalid".to_string());
    }

    let today = Utc::now().date_naive();
    let oldest = today.checked_sub_days(Days::new(365)).unwrap();
    match c.incident_date {
        Some(d) if d <= today && d >= oldest => {}
        _ => errors.push("incidentDate must be within the last 365 days".to_string()),
    }
    match c.claim_type.as_deref() {
        Some(t) if TYPES.contains(&t) => {}
        _ => errors.push("type is not a known claim type".to_string()),
    }
    if let Some(d) = c.description.as_deref() {
        if d.chars().count() > 2000 {
            errors.push("description max 2000 characters".to_string());
        }
    }

    let items = match c.items.as_deref() {
        Some(items) if !items.is_empty() && items.len() <= 100 => items,
        _ => {
            errors.push("items must contain 1 to 100 entries".to_string());
            return (errors, 0);
        }
    };

    for (i, item) in items.iter().enumerate() {
        let quantity_ok = (1..=1000).contains(&item.quantity);
        let price_ok = (1..=10_000_000).contains(&item.unit_price_cents);

        match item.category.as_deref() {
            Some(cat) if CATEGORIES.contains(&cat) => {}
            _ => errors.push(format!("items[{i}].category is not known")),
        }
        match item.description.as_deref() {
            Some(d) if !d.trim().is_empty() && d.chars().count() <= 200 => {}
            _ => errors.push(format!("items[{i}].description is required, max 200 characters")),
        }
        if !quantity_ok {
            errors.push(format!("items[{i}].quantity must be 1 to 1000"));
        }
        if !price_ok {
            errors.push(format!("items[{i}].unitPriceCents must be 1 to 10000000"));
        }
        if quantity_ok && price_ok {
            total_cents += item.quantity as i64 * item.unit_price_cents;
        }
    }

    if total_cents > MAX_TOTAL_CENTS {
        errors.push("total exceeds the 500000.00 limit".to_string());
    }
    (errors, total_cents)
}

fn is_policy_number(s: Option<&str>) -> bool {
    match s {
        Some(s) if s.len() == 12 && s.starts_with("POL-") => s.as_bytes()[4..].iter().all(u8::is_ascii_digit),
        _ => false,
    }
}

fn is_email(s: Option<&str>) -> bool {
    let Some(s) = s else { return false };
    if s.chars().count() > 254 {
        return false;
    }
    let Some(at) = s.find('@') else { return false };
    if at == 0 || s.rfind('@') != Some(at) {
        return false;
    }
    match s[at + 1..].find('.') {
        Some(rel) => {
            let dot = at + 1 + rel;
            dot > at + 1 && dot < s.len() - 1
        }
        None => false,
    }
}

fn bad_request(errors: Vec<String>) -> Response {
    let body = ValidationResult { valid: false, total_cents: 0, errors: Some(errors) };
    (StatusCode::BAD_REQUEST, Json(body)).into_response()
}

async fn validate_claim(Json(claim): Json<ClaimRequest>) -> Response {
    let (errors, total) = validate(&claim);
    if !errors.is_empty() {
        return bad_request(errors);
    }
    Json(ValidationResult { valid: true, total_cents: total, errors: None }).into_response()
}

async fn create_claim(State(pool): State<PgPool>, Json(claim): Json<ClaimRequest>) -> Response {
    let (errors, total) = validate(&claim);
    if !errors.is_empty() {
        return bad_request(errors);
    }

    let inserted: Result<i64, sqlx::Error> = sqlx::query_scalar(
        "INSERT INTO claims (policy_number, claimant_name, claimant_email, incident_date, claim_type, description, total_cents, items) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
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

    match inserted {
        Ok(id) => (
            StatusCode::CREATED,
            [(header::LOCATION, format!("/claims/{id}"))],
            Json(ClaimCreated { id, total_cents: total }),
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[tokio::main]
async fn main() {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://bench@db/claims".to_string());
    let pool = PgPoolOptions::new().max_connections(32).connect_lazy(&url).expect("valid database url");

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/claims/validate", post(validate_claim))
        .route("/claims", post(create_claim))
        .with_state(pool);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
