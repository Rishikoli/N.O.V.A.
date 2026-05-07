// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Shared Physics Types
// ─────────────────────────────────────────────────────────────────────────────
use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

pub type Vec3 = Vector3<f32>;

/// A single tracked debris object (orbital body).
/// Fits neatly in a cache line (72 bytes).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebrisObject {
    /// Unique NORAD-style catalog ID
    pub id: u32,
    /// Position in km, ECI frame
    pub position: [f32; 3],
    /// Velocity in km/s
    pub velocity: [f32; 3],
    /// Physical radius in metres
    pub radius_m: f32,
    /// Mass in kg (for kinetic energy calculations)
    pub mass_kg: f32,
    /// 1-sigma positional uncertainty in km
    pub uncertainty_1sig: f32,
}

impl DebrisObject {
    pub fn pos_vec(&self) -> Vec3 {
        Vec3::new(self.position[0], self.position[1], self.position[2])
    }
    pub fn vel_vec(&self) -> Vec3 {
        Vec3::new(self.velocity[0], self.velocity[1], self.velocity[2])
    }

    /// Linear Keplerian propagation (adequate for dt < 300s in LEO)
    pub fn propagated(&self, dt_sec: f32) -> Self {
        let new_pos = self.pos_vec() + self.vel_vec() * dt_sec;
        let mut copy = self.clone();
        copy.position = [new_pos.x, new_pos.y, new_pos.z];
        copy
    }
}

/// Anisotropic 1-sigma covariance ellipsoid (km per axis)
#[derive(Debug, Clone, Copy)]
pub struct CovarianceEllipsoid {
    /// Along-track (largest), cross-track, radial (most precise)
    pub sigma: Vec3,
}

impl CovarianceEllipsoid {
    /// Default anisotropic model for LEO debris:
    /// along-track ×3, cross-track ×1.5, radial ×1
    pub fn from_isotropic(sigma: f32) -> Self {
        Self {
            sigma: Vec3::new(sigma * 3.0, sigma * 1.5, sigma * 1.0),
        }
    }
}

/// Full diagnostic sample from the Risk Field
#[derive(Debug, Clone, Serialize)]
pub struct RiskSample {
    pub position: [f32; 3],
    /// R(p,t) ∈ [0, 1]
    pub risk: f32,
    /// ID of the debris object with the highest contribution
    pub peak_debris_id: u32,
    pub peak_contribution: f32,
}
