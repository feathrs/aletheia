//! Wires default scaffold implementations into the core engine.

use aletheia_core::{
    AttributeTrustEvaluator, EngineDeps, HeuristicAssessor, JoinBurstAnalyzer, ModerationEngine,
    StoreBundle, VerdictPolicy,
};
use std::sync::Arc;

use crate::memory::{InMemoryCorrelationStore, InMemoryTrustStore};

/// Builds a [`ModerationEngine`] with in-memory stores and heuristic assessors.
pub fn scaffold_engine() -> ModerationEngine {
    ModerationEngine::new(EngineDeps {
        content: Arc::new(HeuristicAssessor),
        trust: Arc::new(AttributeTrustEvaluator),
        behavior: Arc::new(JoinBurstAnalyzer::new()),
        stores: StoreBundle::new(
            Arc::new(InMemoryTrustStore::new()),
            Arc::new(InMemoryCorrelationStore::new()),
        ),
        policy: VerdictPolicy::default(),
    })
}
