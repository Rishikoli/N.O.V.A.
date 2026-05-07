#pragma once

#include <string>
#include <vector>
#include <mutex>
#include <nlohmann/json.hpp>
#include <glm/glm.hpp>
#include "LLMOrchestrator.h"

// Shared data structure for Agent communication
struct Blackboard {
    // Strategic Data
    MissionConfig current_mission;
    std::mutex mission_mutex;

    // Tactical Data
    struct Path {
        std::vector<glm::vec3> points;
        float safety_score;
    };
    std::vector<Path> active_manifolds;
    size_t selected_path_idx = 0;
    std::mutex path_mutex;

    // Safety Data
    float global_risk_level = 0.0f;
    // Note: Risk field will be a volumetric grid in Phase 2
    
    // Telemetry
    glm::vec3 swarm_position;
    glm::vec3 swarm_velocity;
    
    void updateMission(const MissionConfig& config) {
        std::lock_guard<std::mutex> lock(mission_mutex);
        current_mission = config;
    }

    MissionConfig getMission() {
        std::lock_guard<std::mutex> lock(mission_mutex);
        return current_mission;
    }
};
