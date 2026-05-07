mod physics;
mod agents;

use std::time::Duration;
use ax_extract_ws::{Message, WebSocket, WebSocketUpgrade};
use axum::{
    extract::{ws, State}, 
    routing::{get, post}, 
    Json, Router, response::IntoResponse
};
use tower_http::cors::CorsLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;
use tracing::info;
use serde::{Serialize, Deserialize};

use crate::agents::blackboard::{Blackboard, MissionConfig, PathManifold};
use crate::agents::guardian::{GuardianAgent, GuardianConfig};
use crate::agents::orchestrator::OrchestratorAgent;
use crate::agents::navigator::NavigatorAgent;
use crate::physics::catalog::TleLoader;
use crate::physics::types::Vec3;

// ── API & Streaming Structures ──────────────────────────────────────────────

#[derive(Serialize, utoipa::ToSchema)]
struct TelemetrySnapshot {
    engine_tick: u64,
    global_risk: f32,
    alert_status: String,
    position: [f32; 3],
    guardian_ms: f64,
    navigator_ms: f64,
}

#[derive(Serialize)]
struct DebrisProxy {
    id: u32,
    pos: [f32; 3],
    risk_impact: f32,
}

#[derive(Serialize)]
struct StreamState {
    tick: u64,
    pos: [f32; 3],
    risk: f32,
    status: String,
    manifolds: Vec<PathManifold>,
    selected_path: usize,
    proximity_objects: Vec<DebrisProxy>,
}

#[derive(Deserialize, utoipa::ToSchema)]
struct DirectiveRequest {
    text: String,
}

#[derive(Serialize, utoipa::ToSchema)]
struct ScenarioResponse {
    message: String,
    debris_id: u32,
}

#[derive(OpenApi)]
#[openapi(
    paths(get_telemetry, get_mission, get_manifolds, trigger_intercept, post_directive),
    components(schemas(TelemetrySnapshot, MissionConfig, PathManifold, ScenarioResponse, DirectiveRequest))
)]
struct ApiDoc;

// ── API Handlers ─────────────────────────────────────────────────────────────

async fn ws_handler(ws: ws::WebSocketUpgrade, State(board): State<Blackboard>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, board))
}

async fn handle_socket(mut socket: ws::WebSocket, board: Blackboard) {
    let mut interval = tokio::time::interval(Duration::from_millis(50));
    loop {
        interval.tick().await;
        let state = {
            let b = board.read();
            
            // Collect nearest high-risk objects for UI rendering
            let mut prox = Vec::new();
            {
                let hash = b.hash.read();
                let neighbors = hash.query_radius(Vec3::from(b.telemetry.position), 500.0); // 500km radius
                for obj in neighbors.iter().take(50) {
                    prox.push(DebrisProxy {
                        id: obj.id,
                        pos: obj.position,
                        risk_impact: 0.1, // Placeholder for calculated impact
                    });
                }
            }

            StreamState {
                tick: b.engine_tick,
                pos: b.telemetry.position,
                risk: b.global_risk,
                status: b.alert_status.clone(),
                manifolds: b.manifolds.clone(),
                selected_path: b.selected_path,
                proximity_objects: prox,
            }
        };
        let msg = serde_json::to_string(&state).unwrap();
        if socket.send(ws::Message::Text(msg)).await.is_err() { break; }
    }
}

#[utoipa::path(post, path = "/mission/directive", responses((status = 200, body = ScenarioResponse)))]
async fn post_directive(State(board): State<Blackboard>, Json(req): Json<DirectiveRequest>) -> Json<ScenarioResponse> {
    info!("[API] 🧠 Received NLP Directive: {}", req.text);
    {
        let mut b = board.write();
        b.pending_directive = Some(req.text.clone());
    }
    Json(ScenarioResponse {
        message: format!("Directive received. Processing intent: '{}'", req.text),
        debris_id: 0,
    })
}


#[utoipa::path(get, path = "/telemetry", responses((status = 200, body = TelemetrySnapshot)))]
async fn get_telemetry(State(board): State<Blackboard>) -> Json<TelemetrySnapshot> {
    let b = board.read();
    Json(TelemetrySnapshot {
        engine_tick: b.engine_tick,
        global_risk: b.global_risk,
        alert_status: b.alert_status.clone(),
        position: b.telemetry.position,
        guardian_ms: b.guardian_tick_ms,
        navigator_ms: b.navigator_tick_ms,
    })
}

#[utoipa::path(post, path = "/scenario/intercept", responses((status = 200, body = ScenarioResponse)))]
async fn trigger_intercept(State(board): State<Blackboard>) -> Json<ScenarioResponse> {
    info!("[API] 🎯 Triggering INTERCEPT scenario...");
    let interceptor = crate::physics::types::DebrisObject {
        id: 99999,
        position: [-3160.0, 5700.0, 2100.0],
        velocity: [-7.5, 0.0, 0.0],
        radius_m: 5.0,
        mass_kg: 500.0,
        uncertainty_1sig: 2.0,
    };
    {
        let b = board.read();
        b.hash.write().insert(interceptor);
    }
    Json(ScenarioResponse {
        message: "Interceptor deployed on collision course.".into(),
        debris_id: 99999,
    })
}

#[utoipa::path(get, path = "/mission", responses((status = 200, body = MissionConfig)))]
async fn get_mission(State(board): State<Blackboard>) -> Json<MissionConfig> {
    Json(board.read().mission.clone())
}

#[utoipa::path(get, path = "/manifolds", responses((status = 200, body = Vec<PathManifold>)))]
async fn get_manifolds(State(board): State<Blackboard>) -> Json<Vec<PathManifold>> {
    Json(board.read().manifolds.clone())
}

// ── Main Engine ──────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    info!("==========================================");
    info!(" N.O.V.A. RUST ENGINE CORE v0.4.0");
    info!(" (TACTICAL STREAMING ENABLED)");
    info!("==========================================");

    let blackboard = Blackboard::new();

    let mut guardian = GuardianAgent::new(blackboard.clone(), GuardianConfig::default());
    let mut orchestrator = OrchestratorAgent::new(blackboard.clone(), "../scripts/llm_pipeline.py");
    let mut navigator = NavigatorAgent::new(blackboard.clone());

    let loader = TleLoader::new();
    let mut catalog = Vec::new();
    catalog.extend(loader.load_from_file("active.tle", 1000));
    catalog.extend(loader.load_from_file("debris.tle", 1000));
    if !catalog.is_empty() {
        info!("[Engine] ✅ Loaded {} real objects.", catalog.len());
        guardian.load_debris(catalog);
    }

    let api_board = blackboard.clone();
    tokio::spawn(async move {
        let app = Router::new()
            .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
            .route("/telemetry", get(get_telemetry))
            .route("/mission", get(get_mission))
            .route("/mission/directive", post(post_directive))
            .route("/manifolds", get(get_manifolds))
            .route("/scenario/intercept", post(trigger_intercept))
            .route("/ws", get(ws_handler))
            .with_state(api_board)
            .layer(CorsLayer::permissive());

        let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
        info!("🚀 Tactical Server live at http://localhost:8080/docs");
        axum::serve(listener, app).await.unwrap();
    });

    let mut interval = tokio::time::interval(Duration::from_millis(100));
    loop {
        interval.tick().await;
        let dt = Duration::from_millis(100);
        guardian.tick(dt).await;
        orchestrator.tick(dt).await;
        let hash = blackboard.read().hash.clone();
        navigator.tick(dt, &hash.read()).await;
        {
            let mut b = blackboard.write();
            b.engine_tick += 1;
            let vx = b.telemetry.velocity[0];
            let vy = b.telemetry.velocity[1];
            let vz = b.telemetry.velocity[2];
            b.telemetry.position[0] += vx * 0.1;
            b.telemetry.position[1] += vy * 0.1;
            b.telemetry.position[2] += vz * 0.1;
        }
    }
}

mod ax_extract_ws {
    pub use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
}
