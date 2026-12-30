//! The claim, its validation and the responses. Shared by both servers in `src/bin`.
use axum::{
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

pub const INSERT: &str = "INSERT INTO claims (policy_number, claimant_name, claimant_email, incident_date, claim_type, description, total_cents, items) \
                          VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimRequest {
    pub policy_number: Option<String>,
    pub claimant_name: Option<String>,
    pub claimant_email: Option<String>,
    pub incident_date: Option<NaiveDate>,
    #[serde(rename = "type")]
    pub claim_type: Option<String>,
    pub description: Option<String>,
    pub items: Option<Vec<ClaimItem>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimItem {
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

pub fn valid(total_cents: i64) -> Response {
    Json(ValidationResult { valid: true, total_cents, errors: None }).into_response()
}

pub fn invalid(errors: Vec<String>) -> Response {
    let body = ValidationResult { valid: false, total_cents: 0, errors: Some(errors) };
    (StatusCode::BAD_REQUEST, Json(body)).into_response()
}

pub fn created(id: i64, total_cents: i64) -> Response {
    let location = [(header::LOCATION, format!("/claims/{id}"))];
    (StatusCode::CREATED, location, Json(ClaimCreated { id, total_cents })).into_response()
}

const TYPES: [&str; 5] = ["water", "fire", "storm", "theft", "glass"];
const CATEGORIES: [&str; 4] = ["repair", "replacement", "assessment", "other"];
const MAX_TOTAL_CENTS: i64 = 50_000_000;

/// Returns the total in cents, or every rule the claim breaks.
pub fn validate(c: &ClaimRequest) -> Result<i64, Vec<String>> {
    let mut errors = Vec::new();
    let mut total_cents = 0i64;

    if !is_policy_number(c.policy_number.as_deref()) {
        errors.push("policyNumber must be POL- followed by 8 digits".to_string());
    }
    match c.claimant_name.as_deref() {
        Some(n) if !n.trim().is_empty() && at_most(n, 200) => {}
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
    if c.description.as_deref().is_some_and(|d| !at_most(d, 2000)) {
        errors.push("description max 2000 characters".to_string());
    }

    let items = match c.items.as_deref() {
        Some(items) if !items.is_empty() && items.len() <= 100 => items,
        _ => {
            errors.push("items must contain 1 to 100 entries".to_string());
            return Err(errors);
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
            Some(d) if !d.trim().is_empty() && at_most(d, 200) => {}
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
    if errors.is_empty() { Ok(total_cents) } else { Err(errors) }
}

/// Counts code points, but only if the byte length does not already settle it. The C# side does the same.
fn at_most(s: &str, max: usize) -> bool {
    s.len() <= max || s.chars().count() <= max
}

fn is_policy_number(s: Option<&str>) -> bool {
    match s {
        Some(s) if s.len() == 12 && s.starts_with("POL-") => s.as_bytes()[4..].iter().all(u8::is_ascii_digit),
        _ => false,
    }
}

fn is_email(s: Option<&str>) -> bool {
    let Some(s) = s else { return false };
    if !at_most(s, 254) {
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
