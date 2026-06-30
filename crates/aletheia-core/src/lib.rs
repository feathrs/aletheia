//! Orchestrates content assessment, trust evaluation, and behavior analysis into verdicts.

use aletheia_assess::{AssessmentContext, ContentAssessor};
use aletheia_store::StoreBundle;
use aletheia_trust::{BehaviorAnalyzer, BehaviorContext, TrustContext, TrustEvaluator};
use aletheia_types::{
    AssessmentScores, EventDisposition, EventKind, ModerationEvent, RiskScore,
    Verdict, VerdictAction, VerdictHints,
};
use async_trait::async_trait;
use std::sync::Arc;
use thiserror::Error;
use tracing::{debug, instrument};

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("assessment failed: {0}")]
    Assess(#[from] aletheia_assess::AssessError),
    #[error("trust evaluation failed: {0}")]
    Trust(#[from] aletheia_trust::TrustError),
    #[error("behavior analysis failed: {0}")]
    Behavior(#[from] aletheia_trust::BehaviorError),
    #[error("store error: {0}")]
    Store(String),
}

/// Policy thresholds; consumers can tune per deployment.
#[derive(Debug, Clone)]
pub struct VerdictPolicy {
    pub flag_threshold: f64,
    pub restrict_threshold: f64,
    pub remove_threshold: f64,
    pub sanction_threshold: f64,
}

impl Default for VerdictPolicy {
    fn default() -> Self {
        Self {
            flag_threshold: 0.35,
            restrict_threshold: 0.55,
            remove_threshold: 0.75,
            sanction_threshold: 0.9,
        }
    }
}

/// Bundles the pluggable interfaces that feed the moderation core.
pub struct EngineDeps {
    pub content: Arc<dyn ContentAssessor>,
    pub trust: Arc<dyn TrustEvaluator>,
    pub behavior: Arc<dyn BehaviorAnalyzer>,
    pub stores: StoreBundle,
    pub policy: VerdictPolicy,
}

impl EngineDeps {
    pub fn scaffold_in_memory() -> Self {
        use aletheia_assess::HeuristicAssessor;
        use aletheia_trust::{AttributeTrustEvaluator, JoinBurstAnalyzer};

        Self {
            content: Arc::new(HeuristicAssessor),
            trust: Arc::new(AttributeTrustEvaluator),
            behavior: Arc::new(JoinBurstAnalyzer::new()),
            stores: StoreBundle::in_memory(),
            policy: VerdictPolicy::default(),
        }
    }
}

pub struct ModerationEngine {
    deps: EngineDeps,
}

impl ModerationEngine {
    pub fn new(deps: EngineDeps) -> Self {
        Self { deps }
    }

    #[instrument(skip(self), fields(event_id = %event.event_id))]
    pub async fn moderate(&self, event: ModerationEvent) -> Result<Verdict, EngineError> {
        let disposition = event.disposition.clone();
        let context = event.context.clone();

        self.deps
            .stores
            .correlation
            .record_event(&event)
            .await
            .map_err(|e| EngineError::Store(e.to_string()))?;

        let user = primary_user(&event);
        let trust_snapshot = self
            .deps
            .stores
            .trust
            .trust_snapshot(user, &context)
            .await
            .unwrap_or_default();

        let content_score = if let EventKind::Content(content) = &event.kind {
            Some(
                self.deps
                    .content
                    .assess(
                        content,
                        AssessmentContext {
                            event: &event,
                            disposition: disposition.as_ref(),
                            context: &context,
                        },
                    )
                    .await?,
            )
        } else {
            None
        };

        let trust_score = Some(
            self.deps
                .trust
                .evaluate(
                    user,
                    TrustContext {
                        user,
                        context: &context,
                        snapshot: trust_snapshot,
                    },
                )
                .await?,
        );

        let behavior_score = Some(
            self.deps
                .behavior
                .analyze(
                    &event,
                    BehaviorContext {
                        event: &event,
                        context: &context,
                    },
                )
                .await?,
        );

        let scores = AssessmentScores {
            content: content_score,
            trust: trust_score,
            behavior: behavior_score,
        };

        let combined = scores.combined_risk();
        let action = resolve_action(&event, combined, &self.deps.policy, disposition.as_ref());
        let reasons = build_reasons(&scores, action);

        let verdict = Verdict {
            event_id: event.event_id.clone(),
            action,
            combined_score: combined,
            scores,
            reasons,
            hints: hints_for_action(action, &event),
        };

        self.deps
            .behavior
            .observe_verdict(&event, &format!("{:?}", verdict.action))
            .await;

        debug!(
            event_id = %verdict.event_id,
            action = ?verdict.action,
            score = verdict.combined_score.value(),
            "verdict issued"
        );

        Ok(verdict)
    }
}

fn primary_user(event: &ModerationEvent) -> &aletheia_types::UserRef {
    match &event.kind {
        EventKind::Presence(p) => &p.user,
        EventKind::Content(c) => &c.author,
        EventKind::NonContent(n) => &n.actor,
    }
}

/// Maps combined risk to a semantic action; event kind shapes the practical meaning.
fn resolve_action(
    event: &ModerationEvent,
    combined: RiskScore,
    policy: &VerdictPolicy,
    disposition: Option<&EventDisposition>,
) -> VerdictAction {
    if let Some(d) = disposition {
        if d.rules.disabled_rules.iter().any(|r| r == "*") {
            return VerdictAction::Allow;
        }
    }

    let score = combined.value();

    let base = if score >= policy.sanction_threshold {
        VerdictAction::Sanction
    } else if score >= policy.remove_threshold {
        VerdictAction::Remove
    } else if score >= policy.restrict_threshold {
        VerdictAction::Restrict
    } else if score >= policy.flag_threshold {
        VerdictAction::Flag
    } else {
        VerdictAction::Allow
    };

    // Event-kind shapes default enforcement semantics for consumers.
    match (&event.kind, base) {
        (EventKind::Content(_), VerdictAction::Restrict) => VerdictAction::Remove,
        (EventKind::Presence(_), VerdictAction::Remove) => VerdictAction::Restrict,
        (EventKind::NonContent(_), VerdictAction::Remove) => VerdictAction::Flag,
        _ => base,
    }
}

fn build_reasons(scores: &AssessmentScores, action: VerdictAction) -> Vec<String> {
    let mut reasons = scores.all_signals();
    if action != VerdictAction::Allow && reasons.is_empty() {
        reasons.push("elevated_combined_risk".into());
    }
    reasons
}

fn hints_for_action(action: VerdictAction, event: &ModerationEvent) -> VerdictHints {
    let mut hints = VerdictHints::default();

    match (action, &event.kind) {
        (VerdictAction::Sanction, EventKind::Content(_)) => {
            hints.timeout_secs = Some(600);
            hints
                .platform_actions
                .insert("twitch".into(), "timeout".into());
        }
        (VerdictAction::Remove, EventKind::Content(_)) => {
            hints
                .platform_actions
                .insert("twitch".into(), "delete_message".into());
        }
        (VerdictAction::Restrict, EventKind::Presence(_)) => {
            hints
                .platform_actions
                .insert("twitch".into(), "ban_user".into());
        }
        (VerdictAction::Flag, EventKind::NonContent(_)) => {
            hints
                .platform_actions
                .insert("twitch".into(), "review_follow".into());
        }
        _ => {}
    }

    hints
}

/// Async interface for transports to call into.
#[async_trait]
pub trait ModerationService: Send + Sync {
    async fn moderate(&self, event: ModerationEvent) -> Result<Verdict, EngineError>;
}

#[async_trait]
impl ModerationService for ModerationEngine {
    async fn moderate(&self, event: ModerationEvent) -> Result<Verdict, EngineError> {
        ModerationEngine::moderate(self, event).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aletheia_types::{
        ContentEvent, ContentKind, EventKind, ScopedId, UserRef,
    };

    #[tokio::test]
    async fn content_with_link_gets_non_allow_verdict() {
        let engine = ModerationEngine::new(EngineDeps::scaffold_in_memory());
        let event = ModerationEvent {
            event_id: "evt-1".into(),
            observed_at_ms: 1,
            context: ScopedId::new("twitch", "channel", "123"),
            disposition: None,
            kind: EventKind::Content(ContentEvent {
                author: UserRef::new(ScopedId::new("twitch", "user", "u1"))
                    .with_attribute("account_age_days", "0"),
                body: "check https://example.com".into(),
                kind: ContentKind::Message,
                metadata: Default::default(),
            }),
        };

        let verdict = engine.moderate(event).await.expect("moderate");
        assert_ne!(verdict.action, VerdictAction::Allow);
    }
}
