#include "RiskField.h"

#include <algorithm>
#include <cmath>
#include <stdexcept>

// ─────────────────────────────────────────────────────────────────────────────
// Constants
// ─────────────────────────────────────────────────────────────────────────────
namespace {
    constexpr float k_pi     = 3.14159265358979323846f;
    constexpr float k_two_pi = 2.0f * k_pi;

    // Safety scaling factor applied to sigma to get the query radius
    // A debris object with 1-sigma = 2 km has ~3-sigma reach of 6 km.
    constexpr float k_sigma_multiplier = 4.0f;
}

// ─────────────────────────────────────────────────────────────────────────────
RiskField::RiskField(const SpatialHash& hash,
                     float query_radius_km,
                     float risk_threshold)
    : hash_(hash)
    , query_radius_km_(query_radius_km)
    , risk_threshold_(risk_threshold)
{
    if (query_radius_km_ <= 0.0f)
        throw std::invalid_argument("RiskField: query_radius_km must be positive");
}

// ─────────────────────────────────────────────────────────────────────────────
// Isotropic covariance: 1-sigma = debris.uncertainty_1sig
// Scaled anisotropically: radial uncertainty x1, cross-track x1.5,
// along-track x3.0  (typical LEO debris error budget).
// ─────────────────────────────────────────────────────────────────────────────
CovarianceEllipsoid RiskField::default_covariance(const DebrisObject& obj)
{
    float s = obj.uncertainty_1sig; // km
    return CovarianceEllipsoid{
        glm::vec3(s * 3.0f,   // along-track (largest uncertainty)
                  s * 1.5f,   // cross-track
                  s * 1.0f)   // radial (best known)
    };
}

// ─────────────────────────────────────────────────────────────────────────────
// Core Gaussian contribution of one debris object at world point 'p'
//
//   R_i(p) = exp( -½ [ (dx/σx)² + (dy/σy)² + (dz/σz)² ] )
//
// The result is normalised to [0, 1] naturally by the exponential.
// ─────────────────────────────────────────────────────────────────────────────
float RiskField::gaussian_contribution(
    const DebrisObject&       obj,
    const CovarianceEllipsoid& cov,
    const glm::vec3&          point) const
{
    glm::vec3 delta = point - obj.position;

    // Guard against zero-sigma (degenerate debris entry)
    glm::vec3 sigma = glm::max(cov.sigma, glm::vec3(0.001f));

    float exponent = 0.5f * (
        (delta.x / sigma.x) * (delta.x / sigma.x) +
        (delta.y / sigma.y) * (delta.y / sigma.y) +
        (delta.z / sigma.z) * (delta.z / sigma.z)
    );

    return std::exp(-exponent);
}

// ─────────────────────────────────────────────────────────────────────────────
// evaluate: sum contributions from all nearby debris, clamp to [0,1]
// ─────────────────────────────────────────────────────────────────────────────
float RiskField::evaluate(const glm::vec3& point) const
{
    auto candidates = hash_.query_radius(point, query_radius_km_);

    float total_risk = 0.0f;
    for (const DebrisObject* obj : candidates) {
        auto cov  = default_covariance(*obj);
        float contrib = gaussian_contribution(*obj, cov, point);
        if (contrib < risk_threshold_) continue;
        total_risk += contrib;
    }
    return std::min(1.0f, total_risk);
}

// ─────────────────────────────────────────────────────────────────────────────
// evaluate_full: same as evaluate() but also identifies dominant contributor
// ─────────────────────────────────────────────────────────────────────────────
RiskSample RiskField::evaluate_full(const glm::vec3& point) const
{
    auto candidates = hash_.query_radius(point, query_radius_km_);

    RiskSample sample{};
    sample.position = point;

    for (const DebrisObject* obj : candidates) {
        auto cov    = default_covariance(*obj);
        float contrib = gaussian_contribution(*obj, cov, point);
        if (contrib < risk_threshold_) continue;

        sample.risk += contrib;
        if (contrib > sample.peak_contribution) {
            sample.peak_contribution = contrib;
            sample.peak_id           = obj->id;
        }
    }
    sample.risk = std::min(1.0f, sample.risk);
    return sample;
}

// ─────────────────────────────────────────────────────────────────────────────
// evaluate_grid: evaluate R(p) on a uniform voxel grid
// Returns nx*ny*nz samples, row-major (x fastest)
// ─────────────────────────────────────────────────────────────────────────────
std::vector<RiskSample> RiskField::evaluate_grid(
    const glm::vec3& origin,
    int nx, int ny, int nz,
    float step_km) const
{
    std::vector<RiskSample> grid;
    grid.reserve(static_cast<size_t>(nx) * ny * nz);

    for (int iz = 0; iz < nz; ++iz) {
        for (int iy = 0; iy < ny; ++iy) {
            for (int ix = 0; ix < nx; ++ix) {
                glm::vec3 p = origin + glm::vec3(
                    ix * step_km,
                    iy * step_km,
                    iz * step_km
                );
                grid.push_back(evaluate_full(p));
            }
        }
    }
    return grid;
}

// ─────────────────────────────────────────────────────────────────────────────
// Linear Keplerian propagation: pos += vel * dt
// Adequate for short horizons (< 5 min) without full J2 perturbations.
// ─────────────────────────────────────────────────────────────────────────────
glm::vec3 RiskField::propagate_linear(const DebrisObject& obj, float dt_sec)
{
    // velocity is km/s, dt in seconds
    return obj.position + obj.velocity * dt_sec;
}

// ─────────────────────────────────────────────────────────────────────────────
// evaluate_propagated: project all debris dt_sec into the future and evaluate
// without modifying the hash (read-only, thread-safe).
// ─────────────────────────────────────────────────────────────────────────────
float RiskField::evaluate_propagated(const glm::vec3& point, float dt_sec) const
{
    auto candidates = hash_.query_radius(point, query_radius_km_);

    float total_risk = 0.0f;
    for (const DebrisObject* obj : candidates) {
        // Build a ephemeral propagated copy
        DebrisObject future = *obj;
        future.position     = propagate_linear(*obj, dt_sec);

        auto cov     = default_covariance(future);
        float contrib  = gaussian_contribution(future, cov, point);
        if (contrib < risk_threshold_) continue;
        total_risk += contrib;
    }
    return std::min(1.0f, total_risk);
}
