use serde::Serialize;

use crate::error::{HubError, Result};
use crate::feature::{FeatureStatus, Stage};
use crate::hub::Hub;
use crate::ops::review_state::{ReviewWord, remembered, viewed_quiet, word};
use crate::ops::table;

#[derive(Debug, Clone, Serialize)]
pub struct RoleSummary {
    pub role: String,
    pub branch: String,
    pub stage: Stage,
    pub review: Option<ReviewWord>,
    /// The review is marked viewed and has not moved. For the TUI only.
    #[serde(skip)]
    pub viewed_quiet: bool,
}

/// A frozen reference role: a read-only checkout pinned at `sha`, not a
/// member with a change. Pinned open changes are members and stay in `roles`.
#[derive(Debug, Clone, Serialize)]
pub struct FrozenSummary {
    pub role: String,
    pub sha: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeatureSummary {
    pub name: String,
    pub checkout: String,
    pub status: FeatureStatus,
    /// Marked with `feature highlight`.
    pub highlighted: bool,
    /// Latest change per role, in manifest order.
    pub roles: Vec<RoleSummary>,
    /// Frozen reference roles, in record order.
    pub frozen: Vec<FrozenSummary>,
}

/// Open features first, then finished, each group by name.
pub fn list(hub: &Hub) -> Result<Vec<FeatureSummary>> {
    let mut summaries: Vec<FeatureSummary> = hub
        .list_features()?
        .into_iter()
        .map(|f| {
            // Only open review changes are remembered, so other roles get no word.
            let states = remembered(hub, &f);
            let review = |role: &str| states.get(role).and_then(word);
            let quiet = |role: &str| states.get(role).is_some_and(viewed_quiet);
            let mut roles: Vec<RoleSummary> = hub
                .manifest
                .repos
                .iter()
                .filter_map(|repo| {
                    f.last_change(&repo.role).map(|c| RoleSummary {
                        role: repo.role.clone(),
                        branch: c.branch.clone(),
                        stage: c.stage,
                        review: review(&repo.role),
                        viewed_quiet: quiet(&repo.role),
                    })
                })
                .collect();
            // Roles removed from hub.json after the feature used them still show, last.
            for change in &f.changes {
                if hub.manifest.repo(&change.role).is_none()
                    && !roles.iter().any(|r| r.role == change.role)
                {
                    let last = f.last_change(&change.role).expect("change exists");
                    roles.push(RoleSummary {
                        role: change.role.clone(),
                        branch: last.branch.clone(),
                        stage: last.stage,
                        review: review(&change.role),
                        viewed_quiet: quiet(&change.role),
                    });
                }
            }
            let frozen = f
                .pins
                .iter()
                .filter(|p| p.worktree.is_some())
                .map(|p| FrozenSummary {
                    role: p.role.clone(),
                    sha: p.sha.clone(),
                })
                .collect();
            FeatureSummary {
                name: f.name,
                checkout: f.checkout,
                status: f.status,
                highlighted: f.highlighted,
                roles,
                frozen,
            }
        })
        .collect();
    summaries.sort_by_key(|s| s.status != FeatureStatus::Open);
    Ok(summaries)
}

pub fn render_table(summaries: &[FeatureSummary]) -> Vec<String> {
    let rows: Vec<Vec<String>> = summaries
        .iter()
        .map(|s| {
            let roles = s
                .roles
                .iter()
                .map(|r| match &r.review {
                    Some(w) => format!("{}:{}({w})", r.role, r.stage.as_str()),
                    None => format!("{}:{}", r.role, r.stage.as_str()),
                })
                .chain(s.frozen.iter().map(|f| format!("{}:frozen", f.role)))
                .collect::<Vec<_>>()
                .join(" ");
            let status = match s.status {
                FeatureStatus::Open => "open",
                FeatureStatus::Finished => "finished",
            };
            vec![
                if s.highlighted {
                    format!("{} *", s.name)
                } else {
                    s.name.clone()
                },
                status.to_string(),
                s.checkout.clone(),
                roles,
            ]
        })
        .collect();
    table(&["FEATURE", "STATUS", "SESSION", "ROLES"], &rows)
}

pub fn render_json(summaries: &[FeatureSummary]) -> Result<String> {
    serde_json::to_string_pretty(summaries)
        .map_err(|e| HubError::Precondition(format!("serializing features: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewed_quiet_stays_out_of_the_json() {
        let role = RoleSummary {
            role: "api".into(),
            branch: "x".into(),
            stage: Stage::Review,
            review: None,
            viewed_quiet: true,
        };
        let json = serde_json::to_value(&role).unwrap();
        assert!(json.get("viewed_quiet").is_none(), "{json}");
        assert!(json.get("role").is_some(), "{json}");
    }
}
