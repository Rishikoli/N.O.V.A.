// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Temporal Risk Field  R(p, t) ∈ [0, 1]
//
// Each debris object contributes a 3D Gaussian "danger lobe" centred on its
// predicted position, shaped by its positional uncertainty covariance.
// Multiple objects superpose additively, clamped to [0, 1].
//
//   Rᵢ(p) = exp( -½ [ (dx/σx)² + (dy/σy)² + (dz/σz)² ] )
// ─────────────────────────────────────────────────────────────────────────────
use super::{
    spatial_hash::SpatialHash,
    types::{CovarianceEllipsoid, RiskSample, Vec3},
};

pub struct RiskField<'a> {
    hash:             &'a SpatialHash,
    query_radius_km:  f32,
    /// Minimum Gaussian contribution to count (avoids summing noise)
    risk_threshold:   f32,
}

impl<'a> RiskField<'a> {
    pub fn new(hash: &'a SpatialHash, query_radius_km: f32, risk_threshold: f32) -> Self {
        assert!(query_radius_km > 0.0, "query_radius_km must be positive");
        Self { hash, query_radius_km, risk_threshold }
    }

    // ── Covariance Model ──────────────────────────────────────────────────

    /// Anisotropic covariance for a debris object.
    /// along-track ×3, cross-track ×1.5, radial ×1 (standard LEO budget).
    fn covariance(sigma: f32) -> CovarianceEllipsoid {
        CovarianceEllipsoid::from_isotropic(sigma)
    }

    // ── Core Gaussian ─────────────────────────────────────────────────────

    /// Gaussian contribution of one debris object at world point `p`.
    #[inline(always)]
    fn gaussian(delta: Vec3, cov: CovarianceEllipsoid) -> f32 {
        // Clamp sigma to avoid division by zero
        let sx = cov.sigma.x.max(1e-3);
        let sy = cov.sigma.y.max(1e-3);
        let sz = cov.sigma.z.max(1e-3);

        let exponent = 0.5
            * ((delta.x / sx).powi(2)
                + (delta.y / sy).powi(2)
                + (delta.z / sz).powi(2));
        (-exponent).exp()
    }

    // ── Public API ────────────────────────────────────────────────────────

    /// Evaluate R(p, t) — scalar risk value ∈ [0, 1].
    pub fn evaluate(&self, point: Vec3) -> f32 {
        let candidates = self.hash.query_radius(point, self.query_radius_km);
        let total: f32 = candidates
            .iter()
            .filter_map(|obj| {
                let cov = Self::covariance(obj.uncertainty_1sig);
                let g = Self::gaussian(point - obj.pos_vec(), cov);
                if g >= self.risk_threshold { Some(g) } else { None }
            })
            .sum();
        total.min(1.0)
    }

    /// Full diagnostic: risk + dominant contributor.
    pub fn evaluate_full(&self, point: Vec3) -> RiskSample {
        let candidates = self.hash.query_radius(point, self.query_radius_km);
        let mut total_risk      = 0.0_f32;
        let mut peak_id         = 0_u32;
        let mut peak_contrib    = 0.0_f32;

        for obj in &candidates {
            let cov = Self::covariance(obj.uncertainty_1sig);
            let g = Self::gaussian(point - obj.pos_vec(), cov);
            if g < self.risk_threshold { continue; }
            total_risk += g;
            if g > peak_contrib {
                peak_contrib = g;
                peak_id      = obj.id;
            }
        }

        RiskSample {
            position: [point.x, point.y, point.z],
            risk: total_risk.min(1.0),
            peak_debris_id:   peak_id,
            peak_contribution: peak_contrib,
        }
    }

    /// Evaluate R(p, t+dt) with debris propagated `dt_sec` into the future.
    /// Read-only — does not mutate the SpatialHash.
    pub fn evaluate_propagated(&self, point: Vec3, dt_sec: f32) -> f32 {
        let candidates = self.hash.query_radius(point, self.query_radius_km);
        let total: f32 = candidates
            .iter()
            .filter_map(|obj| {
                let future_pos = obj.pos_vec() + obj.vel_vec() * dt_sec;
                let cov = Self::covariance(obj.uncertainty_1sig);
                let g = Self::gaussian(point - future_pos, cov);
                if g >= self.risk_threshold { Some(g) } else { None }
            })
            .sum();
        total.min(1.0)
    }

    /// Evaluate over a uniform voxel grid.
    /// Returns `nx * ny * nz` samples, row-major (x fastest).
    pub fn evaluate_grid(
        &self,
        origin: Vec3,
        nx: usize,
        ny: usize,
        nz: usize,
        step_km: f32,
    ) -> Vec<RiskSample> {
        let mut samples = Vec::with_capacity(nx * ny * nz);
        for iz in 0..nz {
            for iy in 0..ny {
                for ix in 0..nx {
                    let p = origin
                        + Vec3::new(ix as f32, iy as f32, iz as f32) * step_km;
                    samples.push(self.evaluate_full(p));
                }
            }
        }
        samples
    }
}
