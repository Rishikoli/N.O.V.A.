// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Rust API Server
//
// Replaces the FastAPI implementation using Axum + Utoipa.
// Exposes the engine state and mission control over HTTP.
// ─────────────────────────────────────────────────────────────────────────────
use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::{OpenApi, ToSchema};
use utoipa_swagger_ui::SwaggerUi;
use tower_http::cors::CorsLayer;

// Note: In a real MAS, this would read from the shared Blackboard Arc.
// For the standalone API demo, we'll use a local mock state.

#[derive(Serialize, Deserialize, ToSchema)]
struct HealthResponse {
    status: String,
    uptime_sec: f64,
    version: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
struct TelemetryResponse {
    position: [f32; 3],
    risk: f32,
    debris_count: usize,
}

#[derive(OpenApi)]
#[openapi(
    paths(
        health,
        get_telemetry
    ),
    components(
        schemas(HealthResponse, TelemetryResponse)
    ),
    tags(
        (name = "NOVA", description = "N.O.V.A. Engine API")
    )
)]
struct ApiDoc;

#[utoipa::path(
    get,
    path = "/health",
    responses(
        (status = 200, description = "Engine health", body = HealthResponse)
    )
)]
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "NOMINAL".to_string(),
        uptime_sec: 42.0,
        version: "0.4.0".to_string(),
    })
}

#[utoipa::path(
    get,
    path = "/telemetry",
    responses(
        (status = 200, description = "Current telemetry", body = TelemetryResponse)
    )
)]
async fn get_telemetry() -> Json<TelemetryResponse> {
    Json(TelemetryResponse {
        position: [-3200.5, 5700.2, 2100.8],
        risk: 0.42,
        debris_count: 10241,
    })
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .route("/health", get(health))
        .route("/telemetry", get(get_telemetry))
        .layer(CorsLayer::permissive());

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    println!("🚀 N.O.V.A. Rust API live at http://localhost:8080");
    println!("📖 Swagger UI available at http://localhost:8080/docs");
    
    axum::serve(listener, app).await.unwrap();
}
