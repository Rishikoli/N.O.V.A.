#include "LLMOrchestrator.h"
#include <iostream>
#include <stdexcept>
#include <array>
#include <memory>

LLMOrchestrator::LLMOrchestrator(const std::string& script_path) 
    : pipeline_script_path(script_path) {}

MissionConfig LLMOrchestrator::translateIntent(const std::string& prompt) {
    // Sanitize prompt quotes to avoid shell injection in basic popen
    std::string safe_prompt = prompt;
    size_t pos = 0;
    while((pos = safe_prompt.find("'", pos)) != std::string::npos) {
        safe_prompt.replace(pos, 1, "\\'");
        pos += 2;
    }

    std::string command = "python3 " + pipeline_script_path + " '" + safe_prompt + "'";
    std::string json_str = executePythonScript(command);

    try {
        nlohmann::json j = nlohmann::json::parse(json_str);
        return parseJSON(j);
    } catch (const nlohmann::json::parse_error& e) {
        std::cerr << "[ERROR] Failed to parse LLM Output JSON: " << e.what() << "\n";
        std::cerr << "[DEBUG] Raw Output: " << json_str << "\n";
        throw;
    }
}

std::string LLMOrchestrator::executePythonScript(const std::string& command) {
    std::array<char, 128> buffer;
    std::string result;
    
    std::unique_ptr<FILE, decltype(&pclose)> pipe(popen(command.c_str(), "r"), pclose);
    if (!pipe) {
        throw std::runtime_error("popen() failed!");
    }
    while (fgets(buffer.data(), buffer.size(), pipe.get()) != nullptr) {
        result += buffer.data();
    }
    return result;
}

MissionConfig LLMOrchestrator::parseJSON(const nlohmann::json& j) {
    MissionConfig config;
    config.mission_id = j.value("mission_id", "UNKNOWN");
    config.horizon_time_sec = j.value("horizon_time_sec", 0.0);
    
    if (j.contains("constraints")) {
        auto& c = j["constraints"];
        config.constraints.max_delta_v = c.value("max_delta_v", 0.0);
        
        if (c.contains("priority_protect")) {
            for (auto& item : c["priority_protect"]) {
                config.constraints.priority_protect.push_back(item.get<std::string>());
            }
        }
        
        if (c.contains("acceptable_loss")) {
            for (auto& item : c["acceptable_loss"]) {
                LossConstraint lc;
                lc.zone = item.value("zone", "");
                lc.max_degradation_pct = item.value("max_degradation_pct", 0.0);
                config.constraints.acceptable_loss.push_back(lc);
            }
        }
    }
    return config;
}
