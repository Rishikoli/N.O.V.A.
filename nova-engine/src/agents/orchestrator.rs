// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Orchestrator Agent (Strategic)
//
// Translates natural-language operator directives into structured
// MissionConfig JSON via the Gemma E4B Python bridge.
// Runs the LLM call on a background Tokio task so it never blocks the
// physics loop.
// ─────────────────────────────────────────────────────────────────────────────
use std::time::Duration;
use std::process::Stdio;

use tokio::process::Command;
use tokio::sync::oneshot;
use tracing::{info, warn, error};

use super::blackboard::{Blackboard, MissionConfig};

pub struct OrchestratorAgent {
    pub blackboard:   Blackboard,
    script_path:      String,
    pending_rx:       Option<oneshot::Receiver<MissionConfig>>,
}

impl OrchestratorAgent {
    pub fn new(blackboard: Blackboard, script_path: impl Into<String>) -> Self {
        Self {
            blackboard,
            script_path: script_path.into(),
            pending_rx: None,
        }
    }

    /// Spawn an async LLM translation task. Non-blocking — result arrives on
    /// next tick when ready.
    pub fn request_intent(&mut self, directive: String) {
        if self.pending_rx.is_some() {
            warn!("[Orchestrator] LLM request already in flight — ignoring new directive");
            return;
        }

        let (tx, rx) = oneshot::channel();
        self.pending_rx = Some(rx);

        let script = self.script_path.clone();

        tokio::spawn(async move {
            info!("[Orchestrator] Dispatching directive to Gemma E4B: \"{}\"", &directive[..directive.len().min(60)]);
            let result = Command::new("python3")
                .arg(&script)
                .arg(&directive)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output()
                .await;

            let config = match result {
                Ok(out) if out.status.success() => {
                    let raw = String::from_utf8_lossy(&out.stdout);
                    match serde_json::from_str::<MissionConfig>(raw.trim()) {
                        Ok(cfg) => {
                            info!("[Orchestrator] LLM produced MissionConfig: {}", cfg.mission_id);
                            cfg
                        }
                        Err(e) => {
                            warn!("[Orchestrator] JSON parse failed: {} — using mock", e);
                            mock_mission()
                        }
                    }
                }
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr);
                    warn!("[Orchestrator] LLM subprocess error: {}", err);
                    mock_mission()
                }
                Err(e) => {
                    error!("[Orchestrator] Failed to launch python3: {}", e);
                    mock_mission()
                }
            };

            let _ = tx.send(config);
        });
    }

    pub fn name(&self) -> &str { "Orchestrator" }

    pub async fn tick(&mut self, _dt: Duration) {
        // 1. Check for new directives from the API
        let directive = {
            let mut board = self.blackboard.write();
            board.pending_directive.take()
        };

        if let Some(text) = directive {
            self.request_intent(text);
        }

        // 2. Check if an in-flight LLM request has completed
        if let Some(mut rx) = self.pending_rx.take() {

            match rx.try_recv() {

                Ok(config) => {
                    let mut board = self.blackboard.write();
                    info!("[Orchestrator] Applying new MissionConfig: {}", config.mission_id);
                    board.mission = config;
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    // Still pending — put it back
                    self.pending_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    warn!("[Orchestrator] LLM task dropped without sending result");
                }
            }
        }
    }
}

fn mock_mission() -> MissionConfig {
    use super::blackboard::{MissionConstraints, LossConstraint};
    MissionConfig {
        mission_id: "AEGIS-MOCK".into(),
        horizon_time_sec: 172_800.0,
        constraints: MissionConstraints {
            max_delta_v:      2.5,
            priority_protect: vec!["ANTENNA".into(), "BODY".into()],
            acceptable_loss:  vec![LossConstraint {
                zone:                "LEFT_PANEL".into(),
                max_degradation_pct: 15.0,
            }],
        },
    }
}
