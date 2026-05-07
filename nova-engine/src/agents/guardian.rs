// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Guardian Agent (Safety / Environment)
// ─────────────────────────────────────────────────────────────────────────────
use std::time::{Duration, Instant};
use tracing::{info, warn};

use crate::physics::{
    risk_field::RiskField,
    types::{DebrisObject, Vec3},
};
use super::blackboard::Blackboard;

pub struct GuardianConfig {
    pub cell_size_km:         f32,
    pub query_radius_km:      f32,
    pub risk_threshold:       f32,
    pub conjunction_alert_at: f32,
}

impl Default for GuardianConfig {
    fn default() -> Self {
        Self {
            cell_size_km:         10.0,
            query_radius_km:      50.0,
            risk_threshold:       0.01,
            conjunction_alert_at: 0.70,
        }
    }
}

pub struct GuardianAgent {
    blackboard:   Blackboard,
    cfg:          GuardianConfig,
    last_eval_ms: f64,
}

impl GuardianAgent {
    pub fn new(blackboard: Blackboard, cfg: GuardianConfig) -> Self {
        Self { blackboard, cfg, last_eval_ms: 0.0 }
    }

    pub fn load_debris(&mut self, catalog: Vec<DebrisObject>) {
        let board = self.blackboard.read();
        let mut hash = board.hash.write();
        hash.clear();
        let n = catalog.len();
        hash.populate(catalog);
        info!("[Guardian] Loaded {} objects into {} spatial cells", n, hash.cell_count());
    }

    pub fn name(&self) -> &str { "Guardian" }

    pub async fn tick(&mut self, _dt: Duration) {

        let t0 = Instant::now();

        // 1. Evaluate risk using shared hash
        self.evaluate_and_post();

        self.last_eval_ms = t0.elapsed().as_secs_f64() * 1000.0;
        
        let mut board = self.blackboard.write();
        board.guardian_tick_ms = self.last_eval_ms;
    }

    fn evaluate_and_post(&mut self) {
        let (swarm_pos, hash_ptr) = {
            let board = self.blackboard.read();
            let p = &board.telemetry.position;
            (Vec3::new(p[0], p[1], p[2]), board.hash.clone())
        };

        // Scope the lock on the hash
        let hash = hash_ptr.read();
        let rf = RiskField::new(&hash, self.cfg.query_radius_km, self.cfg.risk_threshold);
        let sample = rf.evaluate_full(swarm_pos);

        if sample.risk > self.cfg.conjunction_alert_at {
            warn!(
                "[Guardian] ⚠️  CONJUNCTION ALERT: R={:.3} | threat debris #{}",
                sample.risk, sample.peak_debris_id
            );
        }

        let mut board = self.blackboard.write();
        board.global_risk = sample.risk;
    }
}
