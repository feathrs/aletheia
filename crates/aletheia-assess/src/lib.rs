//! Content assessment: inspect message bodies and content metadata.

use aletheia_types::{ContentEvent, ContentScore, EventDisposition, ModerationEvent, ScopedId};
use async_trait::async_trait;
use thiserror::Error;

/// Context passed to assessors for a single evaluation pass.
#[derive(Debug, Clone)]
pub struct AssessmentContext<'a> {
    pub event: &'a ModerationEvent,
    pub disposition: Option<&'a EventDisposition>,
    pub context: &'a ScopedId,
}

#[derive(Debug, Error)]
pub enum AssessError {
    #[error("content assessment failed: {0}")]
    Failed(String),
}

/// Evaluates textual and structural properties of content-bearing events.
#[async_trait]
pub trait ContentAssessor: Send + Sync {
    async fn assess(
        &self,
        content: &ContentEvent,
        ctx: AssessmentContext<'_>,
    ) -> Result<ContentScore, AssessError>;
}

/// No-op assessor used until real rules are wired in.
pub struct PassthroughAssessor;

#[async_trait]
impl ContentAssessor for PassthroughAssessor {
    async fn assess(
        &self,
        _content: &ContentEvent,
        _ctx: AssessmentContext<'_>,
    ) -> Result<ContentScore, AssessError> {
        Ok(ContentScore::default())
    }
}

/// Basic heuristic assessor scaffold: flags empty-command abuse patterns.
pub struct HeuristicAssessor;

#[async_trait]
impl ContentAssessor for HeuristicAssessor {
    async fn assess(
        &self,
        content: &ContentEvent,
        _ctx: AssessmentContext<'_>,
    ) -> Result<ContentScore, AssessError> {
        use aletheia_types::{ContentKind, RiskScore};

        let body = content.body.trim();
        let mut signals = Vec::new();
        let mut risk = 0.0_f64;

        if body.contains("http://") || body.contains("https://") {
            signals.push("contains_link".into());
            risk = risk.max(0.35);
        }

        if matches!(content.kind, ContentKind::Command) && body.len() > 200 {
            signals.push("oversized_command".into());
            risk = risk.max(0.5);
        }

        if body.chars().count() > 500 {
            signals.push("oversized_body".into());
            risk = risk.max(0.4);
        }

        Ok(ContentScore {
            risk: RiskScore::clamped(risk),
            signals,
        })
    }
}
