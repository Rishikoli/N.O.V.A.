// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — Agent Trait
//
// Every MAS agent implements this trait. The engine calls `tick()` each cycle.
// ─────────────────────────────────────────────────────────────────────────────
use std::time::Duration;
use async_trait::async_trait;

/// All N.O.V.A. agents implement this trait.
#[async_trait]
pub trait Agent: Send + Sync {
    fn name(&self) -> &str;

    /// Called every engine cycle. `dt` is the elapsed time since last tick.
    async fn tick(&mut self, dt: Duration);
}
