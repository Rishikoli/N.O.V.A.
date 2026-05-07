#include <iostream>
#include <vector>
#include <memory>
#include <thread>
#include <chrono>

#include "core/Blackboard.h"
#include "core/OrchestratorAgent.h"
#include "physics/GuardianAgent.h"
#include "ai/NavigatorAgent.h"

int main() {
    std::cout << "==========================================\n";
    std::cout << " N.O.V.A. MULTI-AGENT SYSTEM INITIALIZING\n";
    std::cout << "==========================================\n";

    // 1. Initialize Shared Blackboard
    Blackboard blackboard;

    // 2. Initialize Agents
    auto orchestrator = std::make_shared<OrchestratorAgent>(blackboard, "../scripts/llm_pipeline.py");
    auto guardian = std::make_shared<GuardianAgent>(blackboard);
    auto navigator = std::make_shared<NavigatorAgent>(blackboard);

    std::vector<std::shared_ptr<BaseAgent>> agents = {
        orchestrator, guardian, navigator
    };


    // 3. Mock a Human Input to the Orchestrator
    std::cout << "[Operator] Directive: \"Prioritize antenna protection, allow 10% panel loss.\"\n";
    orchestrator->requestIntentTranslation("Prioritize antenna protection, allow 10% panel loss.");

    // 4. Execution Loop
    bool running = true;
    int ticks = 0;
    auto start_time = std::chrono::steady_clock::now();

    while (running && ticks < 10) { // Run for 10 ticks for demonstration
        auto frame_start = std::chrono::steady_clock::now();
        
        // Agent Update Cycle
        for (auto& agent : agents) {
            agent->tick(0.016); // 60fps delta time
        }

        // Monitoring
        MissionConfig current = blackboard.getMission();
        if (!current.mission_id.empty() && current.mission_id != "UNKNOWN") {
            std::cout << "[Engine] Strategic Update Detected: " << current.mission_id << "\n";
            running = false; // Goal achieved for test
        }

        std::this_thread::sleep_for(std::chrono::milliseconds(100));
        ticks++;
    }

    std::cout << "==========================================\n";
    std::cout << " N.O.V.A. MAS INITIALIZATION SUCCESSFUL\n";
    std::cout << "==========================================\n";

    return 0;
}

