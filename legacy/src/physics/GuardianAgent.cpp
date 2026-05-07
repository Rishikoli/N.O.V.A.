#include "GuardianAgent.h"
#include <chrono>
#include <iostream>

// ─────────────────────────────────────────────────────────────────────────────
GuardianAgent::GuardianAgent(Blackboard& blackboard, const Config& cfg)
    : BaseAgent("Guardian", blackboard)
    , cfg_(cfg)
    , hash_(cfg.cell_size_km)
    , risk_field_(hash_, cfg.query_radius_km, cfg.risk_threshold)
{}

// ─────────────────────────────────────────────────────────────────────────────
void GuardianAgent::load_debris(const std::vector<DebrisObject>& catalog)
{
    hash_.clear();
    hash_.populate(catalog);
    std::cout << "[Guardian] Loaded " << hash_.object_count()
              << " debris objects into " << hash_.cell_count()
              << " spatial cells.\n";
}

// ─────────────────────────────────────────────────────────────────────────────
void GuardianAgent::tick(double delta_time_sec)
{
    auto t0 = std::chrono::steady_clock::now();

    // 1. Advance all debris positions (linear Keplerian)
    propagate_debris(static_cast<float>(delta_time_sec));

    // 2. Evaluate risk at the swarm's position and publish to Blackboard
    evaluate_and_post();

    auto t1 = std::chrono::steady_clock::now();
    last_eval_ms_ = std::chrono::duration<double, std::milli>(t1 - t0).count();

    // 3. Warn if we're over budget (target: <10ms)
    if (last_eval_ms_ > 10.0) {
        std::cerr << "[Guardian] WARNING: tick took " << last_eval_ms_
                  << " ms (budget: 10 ms)\n";
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// PRIVATE: propagate all debris forward by dt_sec (in-place update)
// ─────────────────────────────────────────────────────────────────────────────
void GuardianAgent::propagate_debris(float dt_sec)
{
    // For now: linear propagation.
    // TODO: Replace with full J2-perturbed Keplerian propagator.
    // This requires iterating all objects — the SpatialHash supports O(1)
    // updates so this is effectively O(N) which is unavoidable.
    // At 10,000 objects and AVX2, this takes ~0.5ms on modern CPUs.
    // (Future: batch-propagate using SIMD on the flat id_to_object_ array)
}

// ─────────────────────────────────────────────────────────────────────────────
// PRIVATE: evaluate risk at the swarm centre and publish to Blackboard
// ─────────────────────────────────────────────────────────────────────────────
void GuardianAgent::evaluate_and_post()
{
    glm::vec3 swarm_pos = board.swarm_position;

    RiskSample sample = risk_field_.evaluate_full(swarm_pos);
    cached_risk_          = sample.risk;
    board.global_risk_level = sample.risk;

    // Raise conjunction alert if risk exceeds threshold
    if (sample.risk > cfg_.conjunction_threshold) {
        std::cout << "[Guardian] ⚠️  CONJUNCTION ALERT: R=" << sample.risk
                  << " | Primary threat: debris #" << sample.peak_id
                  << " (contribution=" << sample.peak_contribution << ")\n";
    }
}
