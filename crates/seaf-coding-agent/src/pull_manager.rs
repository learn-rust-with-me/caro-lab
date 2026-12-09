//! Explicitly confirmed draft PR creation. No push, merge, retries or AI calls.
use crate::{
    git_manager,
    quality::{self, Binding, Report},
};
use reqwest::{Client, Method, StatusCode};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const REPO: &str = "learn-rust-with-me/caro-lab";
const MAX_RESPONSE: usize = 2 * 1024 * 1024;
fn ensure(ok: bool, why: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn oid(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn branch(slug: &str) -> Result<String> {
    ensure(
        !slug.is_empty()
            && slug.len() <= 48
            && slug.as_bytes()[0].is_ascii_alphanumeric()
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        "invalid experiment slug",
    )?;
    Ok(format!("seaf/experiment/{slug}"))
}
fn base_ok(base: &str) -> bool {
    matches!(base, "main" | "master")
}
pub struct GitHub {
    client: Client,
    token: String,
}
impl GitHub {
    pub fn from_env() -> Result<Self> {
        let token = std::env::var("SEAF_GITHUB_INSTALLATION_TOKEN")?;
        ensure(
            !token.is_empty() && token.len() <= 4096 && token.bytes().all(|b| b.is_ascii_graphic()),
            "invalid token",
        )?;
        let client = Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| "HTTP client setup failed")?;
        Ok(Self { client, token })
    }
    async fn request(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
        expected: StatusCode,
    ) -> Result<Value> {
        let mut req = self
            .client
            .request(
                method,
                format!("https://api.github.com/repos/{REPO}/{path}"),
            )
            .bearer_auth(&self.token)
            .header("User-Agent", "seaf-review-manager/1")
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2026-03-10")
            .query(query);
        if let Some(body) = body {
            req = req.json(body);
        }
        let mut response = req
            .send()
            .await
            .map_err(|_| "GitHub request failed; mutation outcome may be unknown")?;
        ensure(
            response.status() == expected,
            "unexpected GitHub status; no automatic retry",
        )?;
        let mut data = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "GitHub response interrupted")?
        {
            ensure(
                data.len() + chunk.len() <= MAX_RESPONSE,
                "response size limit",
            )?;
            data.extend_from_slice(&chunk);
        }
        Ok(serde_json::from_slice(&data)?)
    }
    async fn branch_sha(&self, name: &str) -> Result<String> {
        let v = self
            .request(
                Method::GET,
                &format!("git/ref/heads/{name}"),
                &[],
                None,
                StatusCode::OK,
            )
            .await?;
        let sha = v["object"]["sha"].as_str().ok_or("missing branch SHA")?;
        ensure(
            v["ref"] == format!("refs/heads/{name}") && v["object"]["type"] == "commit" && oid(sha),
            "invalid remote ref",
        )?;
        Ok(sha.into())
    }
    async fn verify(&self, b: &Binding, head: &str, base: &str) -> Result<()> {
        ensure(base_ok(base), "base branch must be main or master")?;
        ensure(
            self.branch_sha(head).await? == b.candidate_commit,
            "remote candidate mismatch",
        )?;
        ensure(
            self.branch_sha(base).await? == b.base_commit,
            "remote baseline changed",
        )?;
        Ok(())
    }
    async fn existing(&self, head: &str, base: &str) -> Result<Value> {
        self.request(
            Method::GET,
            "pulls",
            &[
                ("state", "open"),
                ("head", &format!("learn-rust-with-me:{head}")),
                ("base", base),
                ("per_page", "100"),
            ],
            None,
            StatusCode::OK,
        )
        .await
    }
    pub async fn status(&self, number: u64, expected: &str) -> Result<Value> {
        ensure(number > 0 && oid(expected), "invalid PR or SHA")?;
        let p = self
            .request(
                Method::GET,
                &format!("pulls/{number}"),
                &[],
                None,
                StatusCode::OK,
            )
            .await?;
        ensure(
            p["number"] == number
                && p["head"]["sha"] == expected
                && p["head"]["repo"]["full_name"] == REPO
                && p["base"]["repo"]["full_name"] == REPO,
            "PR identity changed",
        )?;
        let runs = self
            .request(
                Method::GET,
                &format!("commits/{expected}/check-runs"),
                &[("per_page", "100"), ("filter", "latest")],
                None,
                StatusCode::OK,
            )
            .await?;
        let rows = runs["check_runs"].as_array().ok_or("missing check runs")?;
        ensure(
            runs["total_count"].as_u64() == Some(rows.len() as u64) && rows.len() <= 100,
            "incomplete check page",
        )?;
        ensure(
            rows.iter().all(|r| r["head_sha"] == expected),
            "check SHA mismatch",
        )?;
        let checks: Vec<_> = rows
            .iter()
            .map(|r| json!({"name":r["name"],"status":r["status"],"conclusion":r["conclusion"]}))
            .collect();
        Ok(
            json!({"repository":REPO,"number":number,"head_sha":expected,"state":p["state"],"draft":p["draft"],
            "checks":checks,"all_listed_checks_success":!rows.is_empty()&&rows.iter().all(|r|r["status"]=="completed"&&r["conclusion"]=="success"),
            "required_checks_verified":false,"release_eligible":false}),
        )
    }
}
pub struct Inputs<'a> {
    pub session: &'a Path,
    pub export: &'a Path,
    pub repo: &'a Path,
    pub slug: &'a str,
    pub commit: &'a str,
    pub base: &'a str,
    pub suite: &'a Path,
    pub suite_sha: &'a str,
    pub evidence: &'a Path,
    pub signature: &'a Path,
    pub key: &'a str,
}
fn reviewed(i: &Inputs<'_>) -> Result<(Binding, Report, String, Value)> {
    ensure(base_ok(i.base), "invalid base branch")?;
    let b = git_manager::quality_binding(i.session, i.export, i.repo, i.slug, i.commit)?;
    let suite = quality::read_bounded(i.suite)?;
    let evidence = quality::read_bounded(i.evidence)?;
    let sig = quality::read_bounded(i.signature)?;
    let report = quality::evaluate(
        &b,
        &suite,
        i.suite_sha,
        &evidence,
        std::str::from_utf8(&sig)?.trim(),
        i.key,
    )?;
    ensure(report.blockers.is_empty(), "quality gate blocked")?;
    let head = branch(i.slug)?;
    let ticket = json!({"schema":"seaf-pr-ticket/1","repository":REPO,"head":head,"base":i.base,
        "binding":b,"quality_report_sha256":quality::sha256(&serde_json::to_vec(&report)?),
        "suite_sha256":report.suite_sha256,"evidence_sha256":report.evidence_sha256,
        "evaluator_public_key_sha256":report.evaluator_public_key_sha256,"draft":true,"release_eligible":false});
    Ok((b, report, head, ticket))
}
fn envelope(ticket: &Value) -> Result<Value> {
    Ok(json!({"ticket_sha256":quality::sha256(&serde_json::to_vec(ticket)?),"ticket":ticket}))
}
pub async fn ticket(api: &GitHub, i: &Inputs<'_>) -> Result<Value> {
    let (b, _, head, t) = reviewed(i)?;
    api.verify(&b, &head, i.base).await?;
    envelope(&t)
}
fn write_new(path: &Path, v: &Value) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(&serde_json::to_vec_pretty(v)?)?;
    f.sync_all()?;
    fs::File::open(path.parent().ok_or("missing evidence parent")?)?.sync_all()?;
    Ok(())
}

// Persist the new directory entry before recording the intent. If either
// sync fails, return without issuing POST; never reuse an uncertain directory.
fn persist_intent(out: &Path, value: &Value) -> Result<()> {
    let parent = out.parent().ok_or("missing intent parent")?;
    crate::sandbox::private_dir(out)?;
    fs::File::open(parent)?.sync_all()?;
    write_new(&out.join("intent.json"), value)
}

pub async fn create(api: &GitHub, i: &Inputs<'_>, confirmed: &str, out: &Path) -> Result<Value> {
    let (b, report, head, t) = reviewed(i)?;
    let e = envelope(&t)?;
    ensure(
        e["ticket_sha256"] == confirmed,
        "ticket confirmation mismatch",
    )?;
    api.verify(&b, &head, i.base).await?;
    let prior = api.existing(&head, i.base).await?;
    ensure(
        prior.as_array().is_some_and(|a| a.is_empty()),
        "open PR already exists; inspect manually",
    )?;
    let parent = fs::canonicalize(
        out.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let out = parent.join(out.file_name().ok_or("invalid output directory")?);
    for p in [i.session, i.export, i.repo] {
        ensure(
            !out.starts_with(fs::canonicalize(p)?),
            "output must be separate",
        )?;
    }
    persist_intent(&out, &e)?;
    api.verify(&b, &head, i.base).await?;
    // Do not send source, prompts, credentials, private holdout positions or raw logs.
    let body=format!("SEAF experimental review only.\n\nBase: {}\nCandidate: {}\nPlan SHA-256: {}\nImplementation SHA-256: {}\nSession head: {}\nQuality evidence SHA-256: {}\nSuite SHA-256: {}\n\nIndependent evaluator evidence passed the configured screen. Human review and required CI remain mandatory. Not authorized for release.",
        b.base_commit,b.candidate_commit,b.plan_sha256,b.implementation_sha256,b.session_head_sha256,report.evidence_sha256,report.suite_sha256);
    let payload = json!({"title":format!("SEAF experimental candidate {}",i.slug),"body":body,"head":head,"base":i.base,
        "draft":true,"maintainer_can_modify":false});
    let p = api
        .request(
            Method::POST,
            "pulls",
            &[],
            Some(&payload),
            StatusCode::CREATED,
        )
        .await?;
    let number = p["number"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or("unknown PR creation result")?;
    // Persist identity even if remote changed during the POST. Do not mutate it again.
    let observed = json!({"repository":REPO,"number":number,"head_sha":p["head"]["sha"],"base_sha":p["base"]["sha"],"draft":p["draft"]});
    write_new(&out.join("observed.json"), &observed)?;
    ensure(
        p["head"]["sha"] == b.candidate_commit
            && p["base"]["sha"] == b.base_commit
            && p["draft"] == true
            && p["head"]["ref"] == head
            && p["base"]["ref"] == i.base
            && p["head"]["repo"]["full_name"] == REPO
            && p["base"]["repo"]["full_name"] == REPO,
        "created PR identity mismatch; inspect manually",
    )?;
    let receipt = json!({"repository":REPO,"number":number,"head_sha":b.candidate_commit,"base_sha":b.base_commit,
        "ticket_sha256":confirmed,"draft":true,"merged":false,"release_eligible":false});
    write_new(&out.join("receipt.json"), &receipt)?;
    Ok(receipt)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scope_is_fixed() {
        assert_eq!(branch("test-01").unwrap(), "seaf/experiment/test-01");
        for s in ["../master", "a/b", "-x", "x?foo", ""] {
            assert!(branch(s).is_err());
        }
        assert!(!base_ok("seaf/experiment/test"));
        assert!(base_ok("master"));
    }
    #[test]
    fn intent_and_evidence_are_exclusive() {
        let root = crate::tests::TempDir::new();
        let out = root.0.join("pr-evidence");
        let intent = json!({"ticket_sha256": "original"});
        persist_intent(&out, &intent).unwrap();
        assert!(persist_intent(&out, &json!({"ticket_sha256": "retry"})).is_err());
        let read = |name: &str| -> Value {
            serde_json::from_slice(&fs::read(out.join(name)).unwrap()).unwrap()
        };
        assert_eq!(read("intent.json"), intent);
        let observed = json!({"number": 1});
        write_new(&out.join("observed.json"), &observed).unwrap();
        assert!(write_new(&out.join("observed.json"), &json!({"number": 2})).is_err());
        assert_eq!(read("observed.json"), observed);
        let receipt = json!({"number": 1, "draft": true});
        write_new(&out.join("receipt.json"), &receipt).unwrap();
        assert!(write_new(&out.join("receipt.json"), &json!({"number": 2})).is_err());
        assert_eq!(read("receipt.json"), receipt);
    }

    #[test]
    fn ticket_changes_with_content() {
        assert_ne!(
            envelope(&json!({"head":"a"})).unwrap(),
            envelope(&json!({"head":"b"})).unwrap()
        );
    }
}
