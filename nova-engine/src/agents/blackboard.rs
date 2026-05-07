// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Shared Blackboard (Agent Communication Bus)
// ─────────────────────────────────────────────────────────────────────────────
use std::sync::Arc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::physics::spatial_hash::SpatialHash;

// ── Mission Config ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default, ToSchema)]
pub struct LossConstraint {
    pub zone:                String,
    pub max_degradation_pct: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, ToSchema)]
pub struct MissionConstraints {
    pub max_delta_v:      f32,
    pub priority_protect: Vec<String>,
    pub acceptable_loss:  Vec<LossConstraint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, ToSchema)]
pub struct MissionConfig {
    pub mission_id:       String,
    pub constraints:      MissionConstraints,
    pub horizon_time_sec: f64,
}

// ── Path Manifold ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Default, ToSchema)]
pub struct PathManifold {
    pub waypoints:    Vec<[f32; 3]>,
    pub safety_score: f32,
    pub delta_v_cost: f32,
}

// ── Telemetry ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Default, ToSchema)]
pub struct SwarmTelemetry {
    pub position:    [f32; 3],
    pub velocity:    [f32; 3],
    pub altitude_km: f32,
    pub fuel_delta_v: f32,
}

// ── The Blackboard ────────────────────────────────────────────────────────────

pub struct BlackboardInner {
    /// Shared 3D Spatial Grid (owned by Blackboard, updated by Guardian)
    pub hash:              Arc<RwLock<SpatialHash>>,
    pub mission:           MissionConfig,
    pub manifolds:         Vec<PathManifold>,
    pub selected_path:     usize,
    pub global_risk:       f32,
    pub alert_status:      String,
    pub telemetry:         SwarmTelemetry,

    pub engine_tick:       u64,
    pub guardian_tick_ms:  f64,
    pub navigator_tick_ms: f64,
    pub pending_directive: Option<String>,
}

#[derive(Clone)]
pub struct Blackboard(pub Arc<RwLock<BlackboardInner>>);

impl Blackboard {
    pub fn new() -> Self {
        let hash = Arc::new(RwLock::new(SpatialHash::new(10.0)));
        Self(Arc::new(RwLock::new(BlackboardInner {
            hash,
            mission: MissionConfig::default(),
            manifolds: Vec::new(),
            selected_path: 0,
            global_risk: 0.0,
            alert_status: "NOMINAL".into(),
            telemetry: SwarmTelemetry {

                position:    [-3200.5, 5700.2, 2100.8],
                velocity:    [7.662, 0.014, -1.092],
                altitude_km: 408.5,
                fuel_delta_v: 124.5,
            },
            engine_tick: 0,
            guardian_tick_ms: 0.0,
            navigator_tick_ms: 0.0,
            pending_directive: None,
        })))
    }

    pub fn read(&self) -> parking_lot::RwLockReadGuard<'_, BlackboardInner> {
        self.0.read()
    }

    pub fn write(&self) -> parking_lot::RwLockWriteGuard<'_, BlackboardInner> {
        self.0.write()
    }
}
