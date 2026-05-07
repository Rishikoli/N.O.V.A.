#pragma once

#include "BaseAgent.h"
#include "LLMOrchestrator.h"
#include <queue>
#include <future>

class OrchestratorAgent : public BaseAgent {
public:
    OrchestratorAgent(Blackboard& blackboard, const std::string& script_path)
        : BaseAgent("Orchestrator", blackboard), orchestrator(script_path) {}

    void tick(double delta_time) override {
        // Check for completed async LLM requests
        if (pending_request.valid()) {
            auto status = pending_request.wait_for(std::chrono::seconds(0));
            if (status == std::future_status::ready) {
                try {
                    MissionConfig new_config = pending_request.get();
                    board.updateMission(new_config);
                } catch (...) {
                    // Log error but keep running
                }
            }
        }
    }

    // Trigger an async update from natural language
    void requestIntentTranslation(const std::string& prompt) {
        if (pending_request.valid()) return; // Don't overlap requests

        pending_request = std::async(std::launch::async, [this, prompt]() {
            return orchestrator.translateIntent(prompt);
        });
    }

private:
    LLMOrchestrator orchestrator;
    std::future<MissionConfig> pending_request;
};
