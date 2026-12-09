//! Deterministic, non-billable protocol fixtures, not AI evidence.
use seaf_ai_provider::{
    AiProvider, Error, Kind, Price, Proposal, ProviderFuture, RawResponse, Request, Route, Router,
    Task, Usage,
};
use serde_json::json;

struct Fixture {
    override_stage: Option<(Task, &'static str)>,
}
impl AiProvider for Fixture {
    fn kind(&self) -> Kind {
        Kind::Mock
    }
    fn complete<'a>(&'a self, request: &'a Request) -> ProviderFuture<'a> {
        Box::pin(async move {
            let context: serde_json::Value =
                serde_json::from_str(&request.context).map_err(|_| Error::InvalidRequest)?;
            if context["workflow"] != "seaf_spec_kit"
                || context["objective"] != crate::fixture::OBJECTIVE
            {
                return Err(Error::InvalidRequest);
            }
            let change = if let Some((_, change)) =
                self.override_stage.filter(|(t, _)| *t == request.task)
            {
                change.to_owned()
            } else {
                match request.task {
                    Task::Specify => json!({"requirements":[{"id":"R1","description":"Saturate at u32::MAX","acceptance":"Maximum remains maximum; other values increment"}]}).to_string(),
                    Task::Clarify => json!({"questions":[]}).to_string(),
                    Task::SpecPlan => json!({"summary":"Use saturating_add","targets":[{"path":crate::fixture::PATH,"requirements":["R1"]}]}).to_string(),
                    Task::SpecTasks => json!({"tasks":[{"id":"T1","path":crate::fixture::PATH,"requirements":["R1"],"depends_on":[],"description":"Replace the exact increment expression"}]}).to_string(),
                    Task::Develop => json!({"edits":[{"path":crate::fixture::PATH,"before":"value + 1","after":"value.saturating_add(1)"}]}).to_string(),
                    Task::SpecVerify => json!({"checks":[{"requirement":"R1","test":"Test maximum and ordinary values","expected":"Maximum saturates, ordinary values increment"}]}).to_string(),
                    Task::Review => json!({"verdict":"reviewable"}).to_string(),
                    _ => return Err(Error::InvalidRequest),
                }
            };
            let proposal = Proposal {
                title: "Synthetic specification fixture".into(),
                rationale: "Offline protocol exercise".into(),
                change,
                tests: vec!["No tests executed by provider".into()],
                risks: vec!["Not real AI evidence".into()],
            };
            Ok(RawResponse {
                text: serde_json::to_string(&proposal).map_err(|_| Error::InvalidProposal)?,
                usage: Usage {
                    input: 256,
                    output: 128,
                },
            })
        })
    }
}
pub fn router() -> Router {
    build(None)
}

/// Known negative acceptance fixture; never selected by an AI response.
#[doc(hidden)]
pub fn invalid_rust_router() -> Router {
    build(Some((
        Task::Develop,
        r#"{"edits":[{"path":"src/math.rs","before":"value + 1","after":"value.seaf_nonexistent_method(1)"}]}"#,
    )))
}
fn build(override_stage: Option<(Task, &'static str)>) -> Router {
    Router::new(
        Task::SPEC
            .into_iter()
            .map(|task| Route {
                task,
                provider: Box::new(Fixture { override_stage }),
                price: Price::default(),
            })
            .collect(),
    )
    .expect("fixture configuration")
}
#[cfg(test)]
pub(crate) fn override_router(stage: Task, change: &'static str) -> Router {
    build(Some((stage, change)))
}
