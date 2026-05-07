#pragma once

#include <string>
#include "Blackboard.h"

class BaseAgent {
public:
    BaseAgent(const std::string& name, Blackboard& blackboard) 
        : agent_name(name), board(blackboard) {}
    
    virtual ~BaseAgent() = default;

    // Called every engine cycle
    virtual void tick(double delta_time) = 0;

    std::string getName() const { return agent_name; }

protected:
    std::string agent_name;
    Blackboard& board;
};
