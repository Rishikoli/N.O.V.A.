# N.O.V.A. Agents Logic Spec (AI-Native) 🤖

This document details the decision-making logic, heuristics, and state machines of the Multi-Agent System.

## 1. Guardian Agent (Safety)
**Goal**: Evaluate collision probability and manage system-wide alert states.

### Heuristic: Gaussian Risk Evaluation
For every object in the 3D neighborhood (queried via Spatial Hash):
1. Calculate distance $d = \|Satellite_{pos} - Debris_{pos}\|$.
2. Calculate risk contribution: $r = e^{-(d^2 / (2 \cdot \sigma^2))}$.
3. $\sigma$ (Uncertainty) is typically set to $5.0km$.
4. **Summation**: $GlobalRisk = \sum r_i$.

### Alert State Machine
- **NOMINAL**: $Risk < 0.3$.
- **WARNING**: $0.3 \le Risk < 0.7$.
- **AVOIDING**: $Risk \ge 0.7$ (Triggers Navigator recalculation).
- **CRITICAL**: $Risk > 1.2$ or time-to-conjunction < 60s.

---

## 2. Navigator Agent (Tactical)
**Goal**: Generate and select trajectory manifolds to minimize risk and Δv cost.

### SMMD (Safe Multi-Manifold Diversion)
- **Generation**: Creates 13 paths by perturbing the current velocity vector in a spherical manifold.
- **Evaluation**: For each path, the agent calculates:
  - `safety_score`: $1.0 - \max(Risk_{path})$.
  - `delta_v_cost`: Magnitude of the required velocity change.
- **Selection Heuristic**:
  $Score = (Safety \cdot 0.8) - (Cost \cdot 0.2)$.
- **Selection Logic**: The agent selects the path with the highest $Score$ and updates the `selected_path` on the Blackboard.

---

## 3. Orchestrator Agent (Strategic)
**Goal**: Bridge the LLM's natural language intent with agent constraints.

### Directive Parsing
The Orchestrator monitors the Blackboard for `MissionIntent` changes.
- **Input**: Natural Language (e.g., "Give me more safety buffer, I don't care about fuel").
- **Output**: Agent Parameter Shifts.
  - Increases $\sigma$ in Guardian.
  - Increases the weight of `safety_score` in Navigator.

---

## 4. Blackboard Protocol
Agents operate on a **Read-Modify-Write** cycle:
1. **Sync**: Read current Blackboard state.
2. **Compute**: Local agent-specific logic (Private state).
3. **Commit**: Write updates back to Blackboard using `RwLock` write-guards.
4. **Frequency**: Main loop ticks at 10Hz, but internal agent logic can sub-tick for higher resolution.
