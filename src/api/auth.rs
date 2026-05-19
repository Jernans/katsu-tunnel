use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::Response,
    Json,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::api::AppState;
use crate::error::{AppError, ApiResult};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,    // token name
    pub role: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Deserialize)]
pub struct TokenRequest {
    pub token: String,  // raw API token
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub success: bool,
    pub jwt: String,
    pub expires_in: i64,
    pub role: String,
}

/// POST /api/v1/auth/token
/// Exchange raw API token for JWT
pub async fn issue_jwt(
    State(state): State<Arc<AppState>>,
    Json(req): Json<TokenRequest>,
) -> ApiResult<Json<TokenResponse>> {
    let api_token = crate::db::queries::validate_api_token(&state.pool, &req.token).await?;

    let now = Utc::now();
    let exp = now + Duration::hours(24);

    let claims = Claims {
        sub: api_token.name.clone(),
        role: api_token.role.clone(),
        iat: now.timestamp(),
        exp: exp.timestamp(),
    };

    let jwt = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(anyhow::anyhow!("JWT encode: {e}")))?;

    Ok(Json(TokenResponse {
        success: true,
        jwt,
        expires_in: 86400,
        role: api_token.role,
    }))
}

/// Middleware: require Bearer JWT or raw API token
pub async fn require_auth(
    State(state): State<Arc<AppState>>,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    // Try master token first (X-Api-Token header)
    let api_key_header = req
        .headers()
        .get("X-Api-Token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if !api_key_header.is_empty() {
        let tok = crate::db::queries::validate_api_token(&state.pool, api_key_header).await?;
        req.extensions_mut().insert(tok);
        return Ok(next.run(req).await);
    }

    // Try JWT Bearer
    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or(AppError::Unauthorized)?;

    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| AppError::Unauthorized)?
    .claims;

    req.extensions_mut().insert(claims);
    Ok(next.run(req).await)
}
