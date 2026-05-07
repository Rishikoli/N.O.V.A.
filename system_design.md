# N.O.V.A. System Design Spec (AI-Native) 🧠

This document provides a structured reference of the data models and communication protocols for LLM context.

## 1. Core Data Models

### Blackboard (Shared State)
`Arc<RwLock<BlackboardStruct>>`
- `engine_tick: u64` - Monotonic counter (100ms increments).
- `global_risk: f32` - Summation of Gaussian risk at current satellite position.
- `alert_status: String` - [NOMINAL, WARNING, AVOIDING, CRITICAL].
- `telemetry: TelemetryStruct`
  - `position: [f32; 3]` - ECI coordinates (km).
  - `velocity: [f32; 3]` - km/s.
- `manifolds: Vec<PathManifold>` - 13 tactical path candidates.
- `selected_path: usize` - Index of the path currently being executed.

### Spatial Hash Grid
- `cell_size: 100.0` (km).
- `storage: HashMap<CellIndex, Vec<DebrisObject>>`.
- `DebrisObject`: `{ id: u32, position: [f32;3], velocity: [f32;3], radius: f32 }`.

---

## 2. Communication Schemas

### WebSocket Broadcast (20Hz)
**Channel**: `ws://localhost:8080/ws`
**JSON Shape**:
```json
{
  "tick": 1234,
  "pos": [0.0, 0.0, 0.0],
  "risk": 0.45,
  "status": "NOMINAL",
  "manifolds": [
    {"waypoints": [[x,y,z], ...], "safety_score": 0.9, "delta_v_cost": 0.02}
  ],
  "selected_path": 0
}
```

### API Endpoints
- `GET /telemetry` -> `TelemetrySnapshot` (Performance metrics + Core state).
- `POST /scenario/intercept` -> Triggers `DebrisObject` injection at collision vector.

---

## 3. Technology Stack Context
- **Runtime**: Tokio (Async).
- **Physics**: SGP4 (Standard aerospace propagation).
- **Linear Algebra**: `nalgebra` (Column-major).
- **Web**: Axum (Router) + Tower (Middleware).
- **Serialization**: Serde (JSON).
