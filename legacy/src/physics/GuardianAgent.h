#pragma once

#include "core/BaseAgent.h"
#include "physics/SpatialHash.h"
#include "physics/RiskField.h"

#include <chrono>
#include <iostream>
#include <random>
#include <vector>

// ─────────────────────────────────────────────────────────────────────────────
// GuardianAgent — the Safety / Environment agent
//
//  Responsibilities:
//   1. Own and maintain the SpatialHash of all tracked debris objects.
//   2. Tick the debris positions forward (linear propagation) each cycle.
//   3. Evaluate the Temporal Risk Field and post the global risk level to
//      the Blackboard so the Navigator and Observer can consume it.
//   4. Flag conjunctions: pairs (satellite, debris) whose TCA risk > threshold.
// ─────────────────────────────────────────────────────────────────────────────
class GuardianAgent : public BaseAgent {
public:
    struct Config {
        float cell_size_km    = 10.0f;  // SpatialHash resolution
        float query_radius_km = 50.0f;  // Risk-field evaluation radius
        float risk_threshold  = 0.01f;  // Minimum Gaussian contribution
        float conjunction_threshold = 0.70f; // Risk level to raise alert
    };

    explicit GuardianAgent(Blackboard& blackboard,
                           const Config& cfg = Config{});

    // Seed the hash with a debris catalog. Called once at startup.
    void load_debris(const std::vector<DebrisObject>& catalog);

    // BaseAgent interface
    void tick(double delta_time_sec) override;

    // ── Accessors (thread-safe read for API server) ──────────────────────────
    float   global_risk()  const noexcept { return cached_risk_; }
    size_t  debris_count() const noexcept { return hash_.object_count(); }
    size_t  cell_count()   const noexcept { return hash_.cell_count(); }
    double  last_eval_ms() const noexcept { return last_eval_ms_; }

    // Evaluate risk at an arbitrary point (used by Navigator / REST API)
    float sample_risk_at(const glm::vec3& point) const {
        return risk_field_.evaluate(point);
    }

    RiskSample sample_risk_full(const glm::vec3& point) const {
        return risk_field_.evaluate_full(point);
    }

private:
    Config        cfg_;
    SpatialHash   hash_;
    RiskField     risk_field_;

    // Cached for Blackboard & telemetry
    float  cached_risk_   = 0.0f;
    double last_eval_ms_  = 0.0;

    // Evaluate risk at the swarm's current position
    void evaluate_and_post();

    // Propagate all debris by dt_sec (linear Keplerian step)
    void propagate_debris(float dt_sec);
};
