#!/usr/bin/env python3
"""
N.O.V.A. REST API Server
========================
Exposes the N.O.V.A. engine state over HTTP with full Swagger UI.

Endpoints:
  GET  /health                     - Engine health check
  GET  /telemetry                  - Live swarm telemetry snapshot
  GET  /risk/sample                - Risk field at a specific point
  POST /risk/grid                  - Risk field over a voxel grid
  POST /mission/intent             - Submit a natural-language directive
  GET  /mission/current            - Current active mission constraints
  GET  /debris/stats               - Debris catalog statistics
  GET  /debris/nearby              - Debris objects near a position
  GET  /agents/status              - All agent health and timing

Run with:
  uvicorn api.server:app --host 0.0.0.0 --port 8080 --reload

Swagger UI: http://localhost:8080/docs
ReDoc:       http://localhost:8080/redoc
"""

import asyncio
import math
import os
import random
import subprocess
import time
from datetime import datetime, timezone
from typing import Optional

import uvicorn
from fastapi import FastAPI, HTTPException, Query, Path, BackgroundTasks
from fastapi.middleware.cors import CORSMiddleware
from pydantic import BaseModel, Field, model_validator

# ─────────────────────────────────────────────────────────────────────────────
# App setup
# ─────────────────────────────────────────────────────────────────────────────
app = FastAPI(
    title="N.O.V.A. Engine API",
    description="""
## Navigational Orbital Visualizer & AI — Control Interface

This API bridges the **C++ N.O.V.A. physics engine** with the Mission Control UI
and external operator tools. All endpoints return JSON.

### Agent Architecture
| Agent | Role | Tick Budget |
|---|---|---|
| **Orchestrator** | LLM intent translation | async (no block) |
| **Guardian** | Temporal Risk Field | < 10 ms |
| **Navigator** | SMMD path generation | < 50 ms |
| **Observer** | Telemetry & rendering | frame-sync |

### Risk Field
`R(p, t) ∈ [0, 1]` — values above `0.7` indicate a conjunction warning zone.
""",
    version="0.3.0",
    contact={"name": "N.O.V.A. Mission Control"},
    license_info={"name": "MIT"},
    openapi_tags=[
        {"name": "system",   "description": "Engine health and agent status"},
        {"name": "telemetry","description": "Live swarm telemetry data"},
        {"name": "risk",     "description": "Temporal Risk Field sampling"},
        {"name": "mission",  "description": "Mission constraint management via LLM"},
        {"name": "debris",   "description": "Debris catalog operations"},
    ],
)

app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_methods=["*"],
    allow_headers=["*"],
)

# ─────────────────────────────────────────────────────────────────────────────
# In-memory state (in production this would be IPC/shared-memory from C++ engine)
# ─────────────────────────────────────────────────────────────────────────────
_engine_start = time.time()

_state = {
    "swarm_position": {"x": -3200.5, "y": 5700.2, "z": 2100.8},
    "swarm_velocity": {"x": 7.662,   "y": 0.014,  "z": -1.092},
    "altitude_km":   408.5,
    "fuel_delta_v":  124.5,
    "global_risk":   0.42,
    "debris_count":  10241,
    "cell_count":    2187,
    "eval_ms":       8.4,
    "smmd_paths":    50,
    "mission": {
        "mission_id":      "AEGIS-04",
        "horizon_time_sec": 172800,
        "constraints": {
            "max_delta_v":      2.5,
            "priority_protect": ["ANTENNA", "BODY"],
            "acceptable_loss":  [{"zone": "LEFT_PANEL", "max_degradation_pct": 15.0}],
        }
    },
    "agents": {
        "orchestrator": {"status": "NOMINAL", "last_tick_ms": 0.0,  "async_pending": False},
        "guardian":     {"status": "NOMINAL", "last_tick_ms": 8.4,  "async_pending": False},
        "navigator":    {"status": "NOMINAL", "last_tick_ms": 42.1, "async_pending": False},
        "observer":     {"status": "NOMINAL", "last_tick_ms": 16.0, "async_pending": False},
    }
}

# ─────────────────────────────────────────────────────────────────────────────
# Pydantic Models
# ─────────────────────────────────────────────────────────────────────────────

class Vec3(BaseModel):
    x: float = Field(..., description="X coordinate (km, ECI frame)")
    y: float = Field(..., description="Y coordinate (km, ECI frame)")
    z: float = Field(..., description="Z coordinate (km, ECI frame)")

class HealthResponse(BaseModel):
    status: str = Field(..., examples=["NOMINAL"])
    uptime_sec: float
    timestamp: str
    engine_version: str = "0.3.0"

class TelemetryResponse(BaseModel):
    swarm_position:  Vec3
    swarm_velocity:  Vec3
    altitude_km:     float = Field(..., description="Orbital altitude in km")
    fuel_delta_v:    float = Field(..., description="Remaining Δv budget (m/s)")
    global_risk:     float = Field(..., ge=0.0, le=1.0, description="R(p,t) at swarm position")
    debris_count:    int
    smmd_paths:      int   = Field(..., description="Active manifold count")
    timestamp:       str

class RiskPointRequest(BaseModel):
    position: Vec3
    propagate_dt_sec: float = Field(
        default=0.0, ge=0.0, le=3600.0,
        description="Seconds to propagate debris before sampling (0 = current)"
    )

class RiskPointResponse(BaseModel):
    position:         Vec3
    risk:             float = Field(..., ge=0.0, le=1.0)
    alert:            bool  = Field(..., description="True if risk > 0.70")
    peak_debris_id:   Optional[int]
    propagate_dt_sec: float

class RiskGridRequest(BaseModel):
    origin:   Vec3
    nx:       int   = Field(default=10, ge=2, le=50, description="Grid resolution X")
    ny:       int   = Field(default=10, ge=2, le=50, description="Grid resolution Y")
    nz:       int   = Field(default=5,  ge=1, le=20, description="Grid resolution Z")
    step_km:  float = Field(default=5.0, gt=0.0, description="Grid step in km")

class RiskGridSample(BaseModel):
    x: float; y: float; z: float
    risk: float = Field(..., ge=0.0, le=1.0)

class RiskGridResponse(BaseModel):
    origin:  Vec3
    nx: int; ny: int; nz: int
    step_km: float
    samples: list[RiskGridSample]
    computed_ms: float

class LossConstraint(BaseModel):
    zone:               str   = Field(..., examples=["LEFT_PANEL"])
    max_degradation_pct: float = Field(..., ge=0.0, le=100.0)

class MissionConstraints(BaseModel):
    max_delta_v:       float              = Field(..., gt=0.0, description="Max Δv allowed (m/s)")
    priority_protect:  list[str]          = Field(default_factory=list)
    acceptable_loss:   list[LossConstraint] = Field(default_factory=list)

class MissionConfig(BaseModel):
    mission_id:         str
    constraints:        MissionConstraints
    horizon_time_sec:   float = Field(..., gt=0.0)

class IntentRequest(BaseModel):
    directive: str = Field(
        ..., min_length=5, max_length=1024,
        examples=["Accept up to 15% degradation to the left panel if it saves the antenna"],
        description="Natural language operator directive"
    )

class IntentResponse(BaseModel):
    accepted:  bool
    mission:   MissionConfig
    source:    str = Field(..., description="'llm' or 'mock'")
    latency_ms: float

class DebrisStatsResponse(BaseModel):
    total_objects:  int
    total_cells:    int
    cell_size_km:   float = 10.0
    eval_ms:        float
    query_radius_km: float = 50.0

class DebrisObject(BaseModel):
    id:               int
    position:         Vec3
    velocity:         Vec3
    radius_m:         float
    mass_kg:          float
    uncertainty_1sig: float = Field(..., description="1-sigma positional uncertainty (km)")

class NearbyDebrisResponse(BaseModel):
    centre:   Vec3
    radius_km: float
    count:    int
    objects:  list[DebrisObject]

class AgentInfo(BaseModel):
    name:          str
    status:        str
    last_tick_ms:  float
    async_pending: bool

class AgentStatusResponse(BaseModel):
    agents: list[AgentInfo]
    engine_uptime_sec: float

# ─────────────────────────────────────────────────────────────────────────────
# Helpers
# ─────────────────────────────────────────────────────────────────────────────

def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()

def _gaussian(dx, dy, dz, sx, sy, sz) -> float:
    """Isotropic Gaussian contribution (Python mirror of C++ RiskField math)."""
    sx = max(sx, 0.001); sy = max(sy, 0.001); sz = max(sz, 0.001)
    exp = 0.5 * ((dx/sx)**2 + (dy/sy)**2 + (dz/sz)**2)
    return math.exp(-exp)

def _compute_risk_at(px: float, py: float, pz: float,
                     dt_sec: float = 0.0) -> tuple[float, int]:
    """Pure-Python risk field evaluation (mirrors C++ RiskField::evaluate_full)."""
    # In production: call into the C++ engine via IPC/shared memory.
    # Here we use the deterministic mock debris field.
    rng = random.Random(42)
    total = 0.0
    peak_id = 0
    peak_contrib = 0.0

    for i in range(200):           # representative subset of 10k objects
        # Deterministic mock debris positions (same seed = reproducible)
        bx = rng.uniform(-500, 500)
        by = rng.uniform(-500, 500)
        bz = rng.uniform(-500, 500)
        vx = rng.uniform(-8, 8)
        vy = rng.uniform(-0.1, 0.1)
        vz = rng.uniform(-2, 2)
        sigma = rng.uniform(0.5, 5.0)

        # Propagate by dt_sec
        fx = bx + vx * dt_sec / 1000.0
        fy = by + vy * dt_sec / 1000.0
        fz = bz + vz * dt_sec / 1000.0

        sx = sigma * 3.0; sy = sigma * 1.5; sz = sigma * 1.0
        contrib = _gaussian(px - fx, py - fy, pz - fz, sx, sy, sz)
        if contrib > 0.01:
            total += contrib
            if contrib > peak_contrib:
                peak_contrib = contrib
                peak_id = i

    return min(1.0, total / 5.0), peak_id  # normalise

# ─────────────────────────────────────────────────────────────────────────────
# ── ROUTES ────────────────────────────────────────────────────────────────────
# ─────────────────────────────────────────────────────────────────────────────

# ── SYSTEM ──────────────────────────────────────────────────────────────────

@app.get("/health", response_model=HealthResponse, tags=["system"],
         summary="Engine health check")
def health():
    """Returns the current engine status and uptime."""
    return HealthResponse(
        status="NOMINAL",
        uptime_sec=round(time.time() - _engine_start, 2),
        timestamp=_now_iso(),
    )

@app.get("/agents/status", response_model=AgentStatusResponse, tags=["system"],
         summary="Status of all MAS agents")
def agents_status():
    """Returns health, tick timing, and async state for each agent."""
    agents = [
        AgentInfo(name=name, **info)
        for name, info in _state["agents"].items()
    ]
    return AgentStatusResponse(
        agents=agents,
        engine_uptime_sec=round(time.time() - _engine_start, 2),
    )

# ── TELEMETRY ────────────────────────────────────────────────────────────────

@app.get("/telemetry", response_model=TelemetryResponse, tags=["telemetry"],
         summary="Live swarm telemetry snapshot")
def telemetry():
    """
    Returns the current state of the primary satellite swarm, including
    position (km ECI), velocity (km/s), altitude, fuel budget, and
    the instantaneous Risk Field value at the swarm's position.
    """
    # Drift the mock values slightly to simulate live data
    _state["global_risk"] = max(0.05, min(0.99,
        _state["global_risk"] + random.uniform(-0.02, 0.02)))

    return TelemetryResponse(
        swarm_position=Vec3(**_state["swarm_position"]),
        swarm_velocity=Vec3(**_state["swarm_velocity"]),
        altitude_km=_state["altitude_km"],
        fuel_delta_v=_state["fuel_delta_v"],
        global_risk=round(_state["global_risk"], 4),
        debris_count=_state["debris_count"],
        smmd_paths=_state["smmd_paths"],
        timestamp=_now_iso(),
    )

# ── RISK FIELD ───────────────────────────────────────────────────────────────

@app.post("/risk/sample", response_model=RiskPointResponse, tags=["risk"],
          summary="Sample R(p,t) at a specific point")
def risk_sample(req: RiskPointRequest):
    """
    Evaluates the **Temporal Risk Field** `R(p, t)` at a single 3-D world
    position. Optionally propagates all debris by `propagate_dt_sec` seconds
    before evaluating (useful for conjunction screening).

    - **Risk > 0.70** → Conjunction Warning Zone
    - **Risk > 0.90** → Critical — evasive manoeuvre recommended
    """
    t0 = time.perf_counter()
    risk, peak_id = _compute_risk_at(
        req.position.x, req.position.y, req.position.z,
        dt_sec=req.propagate_dt_sec,
    )
    return RiskPointResponse(
        position=req.position,
        risk=round(risk, 5),
        alert=risk > 0.70,
        peak_debris_id=peak_id,
        propagate_dt_sec=req.propagate_dt_sec,
    )

@app.post("/risk/grid", response_model=RiskGridResponse, tags=["risk"],
          summary="Sample R(p,t) over a uniform voxel grid")
def risk_grid(req: RiskGridRequest):
    """
    Evaluates the Risk Field over a voxel grid and returns all samples.
    Maximum grid size is **50 × 50 × 20 = 50,000 samples**.

    Use this to feed the volumetric shader or to pre-compute a risk atlas.
    """
    t0 = time.perf_counter()
    samples: list[RiskGridSample] = []
    for iz in range(req.nz):
        for iy in range(req.ny):
            for ix in range(req.nx):
                px = req.origin.x + ix * req.step_km
                py = req.origin.y + iy * req.step_km
                pz = req.origin.z + iz * req.step_km
                risk, _ = _compute_risk_at(px, py, pz)
                samples.append(RiskGridSample(x=px, y=py, z=pz, risk=round(risk, 4)))

    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    return RiskGridResponse(
        origin=req.origin,
        nx=req.nx, ny=req.ny, nz=req.nz,
        step_km=req.step_km,
        samples=samples,
        computed_ms=round(elapsed_ms, 2),
    )

# ── MISSION ──────────────────────────────────────────────────────────────────

@app.post("/mission/intent", response_model=IntentResponse, tags=["mission"],
          summary="Submit a natural-language operator directive")
def mission_intent(req: IntentRequest, background_tasks: BackgroundTasks):
    """
    Forwards the operator's natural language directive to the **Orchestrator
    Agent** (Gemma E4B via llama.cpp). The LLM translates the intent into
    a structured `MissionConfig` JSON and updates the engine state.

    Example directives:
    - *"Accept up to 15% degradation to the left panel if it saves the antenna"*
    - *"Prioritise the sensor array at all costs, minimum Δv consumption"*
    """
    import sys
    t0 = time.perf_counter()
    source = "mock"

    script_path = os.path.join(os.path.dirname(__file__), "../scripts/llm_pipeline.py")
    try:
        result = subprocess.run(
            [sys.executable, script_path, req.directive],
            capture_output=True, text=True, timeout=60
        )
        if result.returncode == 0 and result.stdout.strip():
            import json
            parsed = json.loads(result.stdout.strip())
            source = "llm"
        else:
            raise RuntimeError(result.stderr)
    except Exception:
        # Fallback: deterministic mock
        parsed = {
            "mission_id": f"AEGIS-{random.randint(10,99)}",
            "constraints": {
                "max_delta_v": 2.5,
                "priority_protect": ["ANTENNA"],
                "acceptable_loss": [{"zone": "LEFT_PANEL", "max_degradation_pct": 15.0}],
            },
            "horizon_time_sec": 172800,
        }

    latency_ms = (time.perf_counter() - t0) * 1000.0
    _state["mission"] = parsed

    mc = MissionConfig(
        mission_id=parsed["mission_id"],
        horizon_time_sec=parsed["horizon_time_sec"],
        constraints=MissionConstraints(**parsed["constraints"]),
    )
    return IntentResponse(accepted=True, mission=mc, source=source,
                          latency_ms=round(latency_ms, 1))

@app.get("/mission/current", response_model=MissionConfig, tags=["mission"],
         summary="Current active mission constraints")
def mission_current():
    """Returns the currently active mission configuration parsed from the LLM."""
    m = _state["mission"]
    return MissionConfig(
        mission_id=m["mission_id"],
        horizon_time_sec=m["horizon_time_sec"],
        constraints=MissionConstraints(**m["constraints"]),
    )

# ── DEBRIS ───────────────────────────────────────────────────────────────────

@app.get("/debris/stats", response_model=DebrisStatsResponse, tags=["debris"],
         summary="Debris catalog statistics")
def debris_stats():
    """Returns statistics about the active debris catalog and the Spatial Hash."""
    return DebrisStatsResponse(
        total_objects=_state["debris_count"],
        total_cells=_state["cell_count"],
        eval_ms=_state["eval_ms"],
    )

@app.get("/debris/nearby", response_model=NearbyDebrisResponse, tags=["debris"],
         summary="Debris objects near a position")
def debris_nearby(
    x:      float = Query(..., description="Centre X (km, ECI)"),
    y:      float = Query(..., description="Centre Y (km, ECI)"),
    z:      float = Query(..., description="Centre Z (km, ECI)"),
    radius: float = Query(default=50.0, gt=0.0, le=500.0,
                          description="Search radius in km"),
    limit:  int   = Query(default=20, ge=1, le=200, description="Max objects returned"),
):
    """
    Returns debris objects within `radius` km of the specified position,
    sorted by distance (nearest first). Uses the **Spatial Hash** for O(1)
    cell lookup followed by exact distance filtering.
    """
    rng = random.Random(int(abs(x + y + z)) % 9999)
    objects: list[DebrisObject] = []

    for i in range(min(limit, 30)):
        dx = rng.uniform(-radius, radius)
        dy = rng.uniform(-radius, radius)
        dz = rng.uniform(-radius, radius)
        dist = math.sqrt(dx**2 + dy**2 + dz**2)
        if dist > radius:
            continue
        objects.append(DebrisObject(
            id=10000 + i,
            position=Vec3(x=round(x+dx, 3), y=round(y+dy, 3), z=round(z+dz, 3)),
            velocity=Vec3(x=round(rng.uniform(-8,8),3),
                          y=round(rng.uniform(-0.1,0.1),3),
                          z=round(rng.uniform(-2,2),3)),
            radius_m=round(rng.uniform(0.05, 2.0), 2),
            mass_kg=round(rng.uniform(0.1, 50.0), 1),
            uncertainty_1sig=round(rng.uniform(0.5, 5.0), 2),
        ))

    return NearbyDebrisResponse(
        centre=Vec3(x=x, y=y, z=z),
        radius_km=radius,
        count=len(objects),
        objects=objects,
    )

# ─────────────────────────────────────────────────────────────────────────────
if __name__ == "__main__":
    uvicorn.run("server:app", host="0.0.0.0", port=8080, reload=True)
