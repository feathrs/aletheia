//! User trust evaluation and cross-event behavior analysis.

use aletheia_types::{
    BehaviorScore, EventKind, ModerationEvent, TrustScore, UserRef, ScopedId,
};
use async_trait::async_trait;
use thiserror::Error;

/// Snapshot of a user's stored trust posture at evaluation time.
#[derive(Debug, Clone, Default)]
pub struct TrustSnapshot {
    pub strikes: u32,
    pub reputation: f64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TrustContext<'a> {
    pub user: &'a UserRef,
    pub context: &'a ScopedId,
    pub snapshot: TrustSnapshot,
}

#[derive(Debug, Clone)]
pub struct BehaviorContext<'a> {
    pub event: &'a ModerationEvent,
    pub context: &'a ScopedId,
}

#[derive(Debug, Error)]
pub enum TrustError {
    #[error("trust evaluation failed: {0}")]
    Failed(String),
}

#[derive(Debug, Error)]
pub enum BehaviorError {
    #[error("behavior analysis failed: {0}")]
    Failed(String),
}

/// Long-lived trust posture for a user within a consumer-defined scope.
#[async_trait]
pub trait TrustEvaluator: Send + Sync {
    async fn evaluate(
        &self,
        user: &UserRef,
        ctx: TrustContext<'_>,
    ) -> Result<TrustScore, TrustError>;
}

/// Stateful analysis of user behavior across the event stream.
#[async_trait]
pub trait BehaviorAnalyzer: Send + Sync {
    async fn analyze(
        &self,
        event: &ModerationEvent,
        ctx: BehaviorContext<'_>,
    ) -> Result<BehaviorScore, BehaviorError>;

    /// Called after a verdict is issued so analyzers can update rolling state.
    async fn observe_verdict(&self, event: &ModerationEvent, verdict_action: &str);
}

pub struct PassthroughTrustEvaluator;

#[async_trait]
impl TrustEvaluator for PassthroughTrustEvaluator {
    async fn evaluate(
        &self,
        _user: &UserRef,
        _ctx: TrustContext<'_>,
    ) -> Result<TrustScore, TrustError> {
        Ok(TrustScore::default())
    }
}

pub struct PassthroughBehaviorAnalyzer;

#[async_trait]
impl BehaviorAnalyzer for PassthroughBehaviorAnalyzer {
    async fn analyze(
        &self,
        _event: &ModerationEvent,
        _ctx: BehaviorContext<'_>,
    ) -> Result<BehaviorScore, BehaviorError> {
        Ok(BehaviorScore::default())
    }

    async fn observe_verdict(&self, _event: &ModerationEvent, _verdict_action: &str) {}
}

/// Scaffold analyzer: elevates risk for rapid presence joins without content history.
pub struct JoinBurstAnalyzer {
    // In production this would be backed by CorrelationStore; kept local for scaffold.
}

impl JoinBurstAnalyzer {
    pub fn new() -> Self {
        Self {}
    }
}

impl Default for JoinBurstAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BehaviorAnalyzer for JoinBurstAnalyzer {
    async fn analyze(
        &self,
        event: &ModerationEvent,
        _ctx: BehaviorContext<'_>,
    ) -> Result<BehaviorScore, BehaviorError> {
        use aletheia_types::{PresenceKind, RiskScore};

        if let EventKind::Presence(p) = &event.kind {
            if matches!(p.kind, PresenceKind::Join) {
                return Ok(BehaviorScore {
                    risk: RiskScore::clamped(0.15),
                    signals: vec!["presence_join".into()],
                });
            }
        }
        Ok(BehaviorScore::default())
    }

    async fn observe_verdict(&self, _event: &ModerationEvent, _verdict_action: &str) {}
}

/// Combines trust snapshot hints supplied by the consumer with stored posture.
pub struct AttributeTrustEvaluator;

#[async_trait]
impl TrustEvaluator for AttributeTrustEvaluator {
    async fn evaluate(
        &self,
        user: &UserRef,
        ctx: TrustContext<'_>,
    ) -> Result<TrustScore, TrustError> {
        use aletheia_types::RiskScore;

        let mut risk = 0.0_f64;
        let mut signals = Vec::new();

        if let Some(age) = user.attributes.get("account_age_days") {
            if let Ok(days) = age.parse::<i64>() {
                if days < 1 {
                    signals.push("account_age_under_1d".into());
                    risk = risk.max(0.55);
                } else if days < 7 {
                    signals.push("account_age_under_7d".into());
                    risk = risk.max(0.3);
                }
            }
        }

        if ctx.snapshot.strikes > 0 {
            signals.push("prior_strikes".into());
            risk = risk.max((ctx.snapshot.strikes as f64 * 0.15).min(1.0));
        }

        Ok(TrustScore {
            risk: RiskScore::clamped(risk),
            signals,
        })
    }
}
