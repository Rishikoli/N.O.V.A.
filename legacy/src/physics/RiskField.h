#pragma once

#include "SpatialHash.h"
#include <glm/glm.hpp>
#include <vector>
#include <cstdint>

// ─────────────────────────────────────────────────────────────────────────────
// Volumetric Risk Field   R(p, t)  ∈ [0, 1]
//
//  Each debris object contributes a 3-D Gaussian "danger lobe" centred on its
//  predicted position, shaped by the 3-D covariance of its positional
//  uncertainty.  Multiple objects superpose additively, clamped to [0,1].
//
//  The dominant Gaussian formula used per object is:
//
//        Rᵢ(p) = exp( -½ · (p−μᵢ)ᵀ Σᵢ⁻¹ (p−μᵢ) )
//
//  where Σᵢ = diag(σ², σ², σ²)  (isotropic 1-sigma uncertainty).
//  Non-isotropic covariance support is included via CovarianceEllipsoid.
// ─────────────────────────────────────────────────────────────────────────────

struct CovarianceEllipsoid {
    glm::vec3 sigma;  // km — 1-sigma per axis (x=along-track,y=cross,z=radial)
};

struct RiskSample {
    glm::vec3 position;   // world-space point
    float     risk;       // [0, 1]
    uint32_t  peak_id;    // ID of the dominant debris object
    float     peak_contribution; // contribution from the dominant object
};

// ─────────────────────────────────────────────────────────────────────────────
class RiskField {
public:
    // threshold: objects whose 3-sigma sphere can't reach the query point are
    //            skipped entirely (massive performance win for sparse fields).
    explicit RiskField(const SpatialHash& hash,
                       float query_radius_km = 50.0f,
                       float risk_threshold  = 1e-4f);

    // ── Core evaluation ───────────────────────────────────────────────────────

    // Evaluate R(p, t) at a single 3-D world point.
    // Returns a value in [0,1].
    float evaluate(const glm::vec3& point) const;

    // Full diagnostic: risk value + dominant contributor
    RiskSample evaluate_full(const glm::vec3& point) const;

    // Batch evaluation over a grid — useful for shader upload & profiling
    std::vector<RiskSample> evaluate_grid(
        const glm::vec3& origin,
        int              nx, int ny, int nz,
        float            step_km) const;

    // ── Temporal propagation ─────────────────────────────────────────────────

    // Predict positions dt_sec into the future (2-body Keplerian approximation)
    // and evaluate R(p, t+dt) without modifying the SpatialHash.
    float evaluate_propagated(const glm::vec3& point, float dt_sec) const;

    // ── Config ────────────────────────────────────────────────────────────────
    void set_query_radius(float km)   noexcept { query_radius_km_ = km; }
    void set_risk_threshold(float t)  noexcept { risk_threshold_  = t;  }

    // Returns the isotropic covariance assumption for a given debris object.
    // Override this for anisotropic models.
    static CovarianceEllipsoid default_covariance(const DebrisObject& obj);

private:
    const SpatialHash& hash_;
    float query_radius_km_;
    float risk_threshold_;

    // ── Math helpers ─────────────────────────────────────────────────────────

    // Computes the Gaussian contribution of one debris object at 'point'.
    float gaussian_contribution(
        const DebrisObject&      obj,
        const CovarianceEllipsoid& cov,
        const glm::vec3&         point) const;

    // 2-body linear propagation: new_pos = pos + vel * dt
    // (good to <1 km for dt < 200 s in LEO)
    static glm::vec3 propagate_linear(const DebrisObject& obj, float dt_sec);
};
