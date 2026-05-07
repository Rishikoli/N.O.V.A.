// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Navigator Agent (Tactical / Path Planning)
// ─────────────────────────────────────────────────────────────────────────────
use std::time::{Duration, Instant};
use tracing::{info, info_span, warn};

use crate::physics::{
    risk_field::RiskField,
    spatial_hash::SpatialHash,
    types::Vec3,
};
use super::blackboard::{Blackboard, PathManifold};

pub struct NavigatorAgent {
    blackboard:       Blackboard,
}

impl NavigatorAgent {
    pub fn new(blackboard: Blackboard) -> Self {
        Self { blackboard }
    }

    pub fn name(&self) -> &str { "Navigator" }

    pub async fn tick(&mut self, _dt: Duration, hash: &SpatialHash) {
        let t0 = Instant::now();
        let _span = info_span!("navigator_tick").entered();

        let swarm_pos = {
            let board = self.blackboard.read();
            let p = &board.telemetry.position;
            Vec3::new(p[0], p[1], p[2])
        };

        // 1. Generate Candidate Manifolds
        let manifolds = self.generate_manifolds(swarm_pos, hash);

        // 2. Select Best Path (Cost = Risk * 1000 + Deviation)
        // We want to minimize cost. 
        let best_idx = manifolds
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                // Heuristic: Heavily penalize risk, lightly penalize deviation from center (idx 0)
                let cost_a = a.safety_score * 1000.0 + a.delta_v_cost;
                let cost_b = b.safety_score * 1000.0 + b.delta_v_cost;
                cost_a.partial_cmp(&cost_b).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i)
            .unwrap_or(0);

        // 3. Post to Blackboard
        {
            let mut board = self.blackboard.write();
            
            // If the best path is not the original path (idx 0) and risk is significant
            if best_idx != 0 && manifolds[best_idx].safety_score < manifolds[0].safety_score {
                if board.alert_status != "AVOIDING" {
                    warn!("[Navigator] 🛡️  Initiating AVOIDANCE MANEUVER. Selected manifold #{}", best_idx);
                    board.alert_status = "AVOIDING".into();
                }
            } else if manifolds[0].safety_score < 0.01 {
                board.alert_status = "NOMINAL".into();
            }

            board.manifolds = manifolds;
            board.selected_path = best_idx;
            board.navigator_tick_ms = t0.elapsed().as_secs_f64() * 1000.0;
        }
    }

    fn generate_manifolds(&self, start_pos: Vec3, hash: &SpatialHash) -> Vec<PathManifold> {
        let mut manifolds = Vec::new();
        let rf = RiskField::new(hash, 50.0, 0.01);

        // 13 candidates: 0 is straight, 1-12 are spread in a cone
        for i in 0..13 {
            let spread = if i == 0 { 0.0 } else { 5.0 }; // 5km spread for avoidance
            let angle = (i as f32) * (std::f32::consts::PI * 2.0 / 12.0);
            
            let mut waypoints = Vec::new();
            let mut risk_integral = 0.0;
            
            for step in 1..=6 {
                let dist = step as f32 * 10.0; // 60km horizon
                
                // Project forward along X, with spread on Y/Z
                let p = start_pos + Vec3::new(
                    dist, 
                    angle.cos() * spread * (step as f32 / 6.0), 
                    angle.sin() * spread * (step as f32 / 6.0)
                );
                
                waypoints.push([p.x, p.y, p.z]);
                
                // Sample risk at this waypoint
                // In a real SMMD, we'd integrate along the whole segment
                risk_integral += rf.evaluate(p);
            }

            manifolds.push(PathManifold {
                waypoints,
                safety_score: risk_integral, // Lower is better
                delta_v_cost: spread * 0.1,  // Mock fuel cost
            });
        }

        manifolds
    }
}
