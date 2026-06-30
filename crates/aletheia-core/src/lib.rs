//! Moderation core: platform-agnostic types, pluggable traits, and verdict orchestration.
//!
//! Concrete persistence backends and transport live outside this crate; the server
//! binary glues implementations to [`EngineDeps`].

mod assess;
mod engine;
mod store;
mod trust;
mod types;

pub use assess::{
    AssessError, AssessmentContext, ContentAssessor, HeuristicAssessor, PassthroughAssessor,
};
pub use engine::{EngineDeps, EngineError, ModerationEngine, ModerationService, VerdictPolicy};
pub use store::{
    CorrelationKey, CorrelationState, CorrelationStore, StoreBundle, StoreError, TrustRecord,
    TrustStore,
};
pub use trust::{
    AttributeTrustEvaluator, BehaviorAnalyzer, BehaviorContext, BehaviorError, JoinBurstAnalyzer,
    PassthroughBehaviorAnalyzer, PassthroughTrustEvaluator, TrustContext, TrustError,
    TrustEvaluator, TrustSnapshot,
};
pub use types::*;
