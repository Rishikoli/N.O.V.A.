# N.O.V.A. Multi-Agent System (MAS) Specification

This document defines the specialized agents that constitute the N.O.V.A. (Navigational Orbital Visualizer & AI) ecosystem. Each agent operates autonomously on a shared **Synchronous Blackboard**, ensuring deterministic physics and real-time AI adaptability.

## 1. Strategic Agent (The Orchestrator)
**Primary Goal**: High-level mission planning and human intent translation.
- **Tech Stack**: Gemma E4B (quantized), Python/llama.cpp bridge.
- **Input**: Natural Language Operator Directives.
- **Output**: Mission Constraints JSON (Priority assets, acceptable degradation, $\Delta v$ limits).
- **Status**: [ACTIVE] Base implementation complete in `src/core/LLMOrchestrator`.

## 2. Safety Agent (The Guardian)
**Primary Goal**: Environmental risk assessment and collision avoidance.
- **Tech Stack**: C++, Spatial Hash Grid, Gaussian Uncertainty Models.
- **Input**: Orbital State Vectors (TLEs), Debris Database.
- **Output**: Temporal Risk Field $R(\vec{p}, t)$, collision probability maps.
- **Status**: [PENDING] Refactoring from standard physics engine to Agent interface.

## 3. Tactical Agent (The Navigator)
**Primary Goal**: Swarm trajectory generation and optimization.
- **Tech Stack**: C++, Soft Manifold Mode Decomposition (SMMD).
- **Input**: Mission Constraints (from Strategic), Risk Field (from Safety).
- **Output**: Manifold of safe paths, optimal control sequences.
- **Status**: [PENDING] Placeholder logic to be replaced with full SMMD implementation.

## 4. Interface Agent (The Observer)
**Primary Goal**: Telemetry visualization and operator feedback loop.
- **Tech Stack**: OpenGL 3.3 (C++), React/Vite (nova-ui).
- **Input**: Blackboard State (Telemetry, Manifolds, Risk Fields).
- **Output**: Volumetric Risk Field rendering, High-density Dashboard telemetry.
- **Status**: [PARTIAL] React UI mockup and C++ OpenGL context established.

---

## Agent Communication Pattern: The Blackboard
All agents communicate via a central `Blackboard` structure. 
1. **Guardian** writes the Risk Field.
2. **Orchestrator** writes Mission Constraints.
3. **Navigator** reads both and writes the Selected Path.
4. **Observer** reads everything to render the final frame.
