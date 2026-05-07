#pragma once

#include <string>
#include <vector>
#include <nlohmann/json.hpp>

struct LossConstraint {
    std::string zone;
    double max_degradation_pct;
};

struct MissionConstraints {
    double max_delta_v;
    std::vector<std::string> priority_protect;
    std::vector<LossConstraint> acceptable_loss;
};

struct MissionConfig {
    std::string mission_id;
    MissionConstraints constraints;
    double horizon_time_sec;
};

class LLMOrchestrator {
public:
    LLMOrchestrator(const std::string& script_path);
    
    // Translates human intent into the strict structured MissionConfig
    MissionConfig translateIntent(const std::string& prompt);

private:
    std::string pipeline_script_path;
    
    std::string executePythonScript(const std::string& args);
    MissionConfig parseJSON(const nlohmann::json& j);
};
