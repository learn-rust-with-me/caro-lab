//! Host-owned immutable policy and numeric observations.
//! Telemetry is untrusted data, never interpreted as a command or path.
use crate::{check, hex, id, Error, Result, MAX_METADATA};
use seaf_coding_agent::Snapshot;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_APPS: usize = 16;
const MAX_RULES: usize = 16;
const MAX_VALUE: u64 = 1_000_000_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Above,
    Below,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub metric: String,
    pub unit: String,
    pub direction: Direction,
    pub threshold: u64,
    pub priority: u8,
    pub objective: String,
    pub source_paths: Vec<String>,
}
impl Rule {
    fn valid(&self) -> bool {
        id(&self.metric)
            && id(&self.unit)
            && self.threshold <= MAX_VALUE
            && self.priority <= 100
            && !self.objective.trim().is_empty()
            && self.objective.len() <= 1400
            && !self.objective.chars().any(char::is_control)
            && (1..=4).contains(&self.source_paths.len())
            && self.source_paths.iter().all(|p| Snapshot::allows_path(p))
            && self.source_paths.iter().collect::<BTreeSet<_>>().len() == self.source_paths.len()
    }
    fn violated(&self, value: u64) -> bool {
        match self.direction {
            Direction::Above => value > self.threshold,
            Direction::Below => value < self.threshold,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Application {
    pub id: String,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub schema: String,
    pub applications: Vec<Application>,
}
impl Registry {
    pub fn parse(raw: &[u8]) -> Result<Self> {
        check(
            !raw.is_empty() && raw.len() <= MAX_METADATA,
            "registry_size",
        )?;
        let r: Self = serde_json::from_slice(raw)?;
        r.validate()?;
        Ok(r)
    }
    pub fn validate(&self) -> Result<()> {
        check(
            self.schema == "seaf-sdk-registry/1"
                && (1..=MAX_APPS).contains(&self.applications.len()),
            "registry",
        )?;
        let mut apps = BTreeSet::new();
        for app in &self.applications {
            check(
                id(&app.id) && apps.insert(&app.id) && (1..=MAX_RULES).contains(&app.rules.len()),
                "application",
            )?;
            let mut metrics = BTreeSet::new();
            for r in &app.rules {
                check(r.valid() && metrics.insert(&r.metric), "metric_rule")?;
            }
        }
        Ok(())
    }
    pub(crate) fn app(&self, app: &str) -> Result<&Application> {
        self.applications
            .iter()
            .find(|a| a.id == app)
            .ok_or(Error::Invalid("unknown_application"))
    }
    pub fn select(&self, o: &Observation) -> Result<Option<Selection>> {
        self.validate()?;
        o.validate(self)?;
        let app = self.app(&o.application)?;
        let chosen = app
            .rules
            .iter()
            .filter_map(|r| {
                let m = o.measurements.iter().find(|m| m.metric == r.metric)?;
                r.violated(m.value).then_some((r, m))
            })
            .min_by(|(a, _), (b, _)| {
                (100 - a.priority, &a.metric).cmp(&(100 - b.priority, &b.metric))
            });
        Ok(chosen.map(|(r,m)|{
            let mut source_paths=r.source_paths.clone();source_paths.sort();
            let objective=format!("{} Observed metric {}: {} {}. Policy triggers when value is {} {} {}. Measurement is an unverified operator observation.",
                r.objective,r.metric,m.value,r.unit,match r.direction{Direction::Above=>"above",Direction::Below=>"below"},r.threshold,r.unit);
            Selection{metric:r.metric.clone(),unit:r.unit.clone(),value:m.value,direction:r.direction,
                threshold:r.threshold,priority:r.priority,objective,source_paths}
        }))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    pub metric: String,
    pub unit: String,
    pub value: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub schema: String,
    pub application: String,
    pub sample_id: String,
    pub source_revision_claimed: String,
    pub observed_at: u64,
    pub evidence_sha256_claimed: String,
    pub measurements: Vec<Measurement>,
}
impl Observation {
    pub fn parse(raw: &[u8], r: &Registry) -> Result<Self> {
        check(
            !raw.is_empty() && raw.len() <= MAX_METADATA,
            "observation_size",
        )?;
        let o: Self = serde_json::from_slice(raw)?;
        r.validate()?;
        o.validate(r)?;
        Ok(o)
    }
    pub fn validate(&self, r: &Registry) -> Result<()> {
        check(
            self.schema == "seaf-sdk-observation/1"
                && id(&self.application)
                && id(&self.sample_id)
                && hex(&self.source_revision_claimed, 40)
                && hex(&self.evidence_sha256_claimed, 64)
                && self.observed_at > 0,
            "observation_identity",
        )?;
        let app = r.app(&self.application)?;
        // Require each preregistered metric exactly once, in its own unit.
        check(
            self.measurements.len() == app.rules.len(),
            "measurement_count",
        )?;
        let mut seen = BTreeSet::new();
        for m in &self.measurements {
            check(
                m.value <= MAX_VALUE
                    && seen.insert(&m.metric)
                    && app
                        .rules
                        .iter()
                        .any(|r| r.metric == m.metric && r.unit == m.unit),
                "measurement_scope_or_unit",
            )?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub metric: String,
    pub unit: String,
    pub value: u64,
    pub direction: Direction,
    pub threshold: u64,
    pub priority: u8,
    pub objective: String,
    pub source_paths: Vec<String>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn registry() -> Registry {
        Registry {
            schema: "seaf-sdk-registry/1".into(),
            applications: [
                (
                    "caro-lab",
                    "missed-threats",
                    "count",
                    Direction::Above,
                    0,
                    "crates/caro-engine/src/search.rs",
                ),
                (
                    "ai-book-translator",
                    "untranslated-segments",
                    "count",
                    Direction::Above,
                    0,
                    "src/translation.rs",
                ),
            ]
            .into_iter()
            .map(
                |(app, metric, unit, direction, threshold, path)| Application {
                    id: app.into(),
                    rules: vec![Rule {
                        metric: metric.into(),
                        unit: unit.into(),
                        direction,
                        threshold,
                        priority: 80,
                        objective:
                            "Improve the measured regression without changing protected policy."
                                .into(),
                        source_paths: vec![path.into()],
                    }],
                },
            )
            .collect(),
        }
    }
    pub(crate) fn observation(app: &Application) -> Observation {
        Observation {
            schema: "seaf-sdk-observation/1".into(),
            application: app.id.clone(),
            sample_id: "sample-01".into(),
            source_revision_claimed: "a".repeat(40),
            observed_at: 1,
            evidence_sha256_claimed: "b".repeat(64),
            measurements: app
                .rules
                .iter()
                .map(|r| Measurement {
                    metric: r.metric.clone(),
                    unit: r.unit.clone(),
                    value: 5,
                })
                .collect(),
        }
    }
    #[test]
    fn threshold_and_priority_are_deterministic() {
        let mut r = registry();
        let mut second = r.applications[0].rules[0].clone();
        second.metric = "a-latency".into();
        second.unit = "milliseconds".into();
        second.threshold = 2;
        r.applications[0].rules.push(second);
        let mut o = observation(&r.applications[0]);
        assert_eq!(r.select(&o).unwrap().unwrap().metric, "a-latency");
        o.measurements[1].value = 2;
        assert_eq!(r.select(&o).unwrap().unwrap().metric, "missed-threats");
        o.measurements[0].value = 0;
        assert!(r.select(&o).unwrap().is_none());
        r.applications[0].rules[0].direction = Direction::Below;
        r.applications[0].rules[0].threshold = 1;
        assert_eq!(r.select(&o).unwrap().unwrap().metric, "missed-threats");
    }
    #[test]
    fn rejects_scope_and_duplicate_data() {
        let mut r = registry();
        let mut o = observation(&r.applications[0]);
        o.measurements[0].unit = "bytes".into();
        assert!(r.select(&o).is_err());
        o = observation(&r.applications[0]);
        o.application = "unknown".into();
        assert!(r.select(&o).is_err());
        r.applications[0].rules[0].source_paths = vec!["../secret.rs".into()];
        assert!(r.validate().is_err());
        let mut r = registry();
        r.applications.push(r.applications[0].clone());
        assert!(r.validate().is_err());
    }
}
