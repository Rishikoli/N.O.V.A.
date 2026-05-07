# N.O.V.A. Architecture Deep Dive 🏗️

This document details the technical implementation of the N.O.V.A. physics engine and its Multi-Agent System (MAS).

## 1. The Physics Engine

### 🌍 Orbital Propagation (SGP4)
N.O.V.A. utilizes the **SGP4 (Simplified General Perturbations v4)** model to propagate real-world Two-Line Element (TLE) sets. Unlike simple Keplerian physics, SGP4 accounts for:
- Earth's non-spherical shape (oblateness).
- Atmospheric drag (important for LEO satellites).
- Solar and Lunar gravitational perturbations.

### 📦 Spatial Hashing (O(1) Collision Detection)
To maintain 60FPS performance while tracking thousands of objects, we use a **3D Spatial Hash Grid**.
- **Cell Size**: 100km³
- **Efficiency**: Instead of $O(N^2)$ checks, agents query only neighboring cells, achieving near $O(1)$ complexity for local risk assessment.

### 🌫️ Gaussian Risk Field (GRF)
Risk is not binary. N.O.V.A. models debris as a **Gaussian Probability Distribution** in 3D space.
$$R(p) = \sum e^{-\frac{\|p - p_i\|^2}{2\sigma^2}}$$
The **Guardian Agent** sums these distributions to create a continuous "Risk Fog," allowing the Navigator to find the path of least resistance.

---

## 2. Multi-Agent System (MAS)

The system is built on a **Blackboard Architecture**, where agents communicate via a thread-safe, shared memory bus (`Arc<RwLock<Blackboard>>`).

### 🛡️ Guardian Agent (The Safety Net)
- **Role**: Continuously evaluates the Global Risk Field.
- **Frequency**: 100Hz.
- **Logic**: If the summation of risk at the satellite's current or predicted position exceeds a threshold ($> 0.8\mu$), it broadcasts a `CRITICAL_ALERT`.

### 🧭 Navigator Agent (The Tactician)
- **Role**: Path planning using **SMMD (Safe Multi-Manifold Diversion)**.
- **Strategy**: 
  - Generates 13 candidate trajectory manifolds.
  - Heuristically scores each path based on: `Safety Score` vs `Propulsion Cost (Δv)`.
  - Automatically switches the "Active Path" when the current one becomes high-risk.

### 🧠 Orchestrator Agent (The Intent Bridge)
- **Role**: Translates human natural language into tactical constraints.
- **Integration**: Interfaces with **Gemma E4B** via a local `llama.cpp` pipeline.
- **Example**: "Prioritize antenna safety even if fuel consumption increases by 20%."

---

## 3. Communication Layer

### WebSocket Telemetry
The engine broadcasts a binary-packed JSON state every 50ms to the **Tactical Dashboard**.
- **Port**: 8080
- **Path**: `/ws`

### REST Control Plane
- **`/telemetry`**: Snapshot of current engine state.
- **`/scenario/intercept`**: Injects a custom debris object for testing avoidance logic.
- **`/docs`**: Interactive Swagger documentation.
