# N.O.V.A. 🛰️
### Navigational Orbital Visualizer & AI

**N.O.V.A.** is a next-generation, high-performance Multi-Agent System (MAS) designed for autonomous satellite swarm navigation and real-time orbital risk evaluation. Powered by a memory-safe **Rust Engine** and a real-time **React/TypeScript Tactical Dashboard**, it bridges the gap between aerospace physics and autonomous AI orchestration.

---

## 🌌 Key Features
- **🦀 Rust-Powered Physics Core**: Sub-millisecond risk evaluation using 3D Spatial Hashing and Gaussian Risk Field superposition.
- **📡 Real-World TLE Integration**: Live tracking of 2,000+ objects from the NORAD catalog (Active Satellites & Cosmos-2251 Debris).
- **🤖 Autonomous Multi-Agent System**:
  - **Guardian Agent**: Real-time safety monitor & collision predictor.
  - **Navigator Agent**: Tactical SMMD manifold generator (Path planning).
  - **Orchestrator Agent**: NLP-to-Directive bridge using local LLM inference (llama.cpp).
- **⏱️ 20Hz WebSocket Streaming**: Low-latency telemetry broadcast to the 3D dashboard.
- **🛠️ Swagger UI Integration**: Automated API documentation and scenario injection control.

---

## 🏗️ System Architecture
```mermaid
graph TD
    A[Real TLE Data] --> B(Rust Engine Core)
    B --> C{Blackboard}
    C --> D[Guardian Agent]
    C --> E[Navigator Agent]
    C --> F[Orchestrator Agent]
    D -- Alert --> C
    E -- Path Selection --> C
    F -- Mission Intent --> C
    C --> G[Axum API / WebSocket]
    G --> H[React Tactical Dashboard]
```

---

## 🚀 Getting Started

### 1. Launch the Rust Engine
```bash
cd nova-engine
cargo run --release
```
*The engine will download latest TLEs and start the MAS loop at [http://localhost:8080](http://localhost:8080)*

### 2. Launch the Tactical UI
```bash
cd nova-ui
npm install
npm run dev
```
*Access the dashboard at [http://localhost:5173](http://localhost:5173)*

---

## 🧪 Scenario Testing
Trigger a high-speed collision avoidance maneuver directly from your terminal:
```bash
curl -X POST http://localhost:8080/scenario/intercept
```
Watch the **SYS.STATE** flip to `AVOIDING` as the Navigator Agent reroutes the satellite through calculated safety manifolds.

---

## 📜 Documentation Index
- [Architecture Deep Dive](./ARCHITECTURE.md) - Physics & Agent Coordination
- [AI Orchestration Guide](./ORCHESTRATION_GUIDE.md) - LLM NLP Directives
- [API Reference](./nova-engine/docs) - Swagger /openapi.json

---

**Built by N.O.V.A. Mission Control**
*Precision Navigation. Autonomous Safety. Orbital Clarity.*
