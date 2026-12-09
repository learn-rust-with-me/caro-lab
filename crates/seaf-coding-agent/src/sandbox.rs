//! SEAF v0.8: host-confirmed, review-only sandbox evidence. Rootless Linux only
//! for execution. No Git writes, promotion, release, or general command API.
#[cfg(target_os = "linux")]
pub(crate) mod podman;
pub(crate) mod staging;

use crate::spec::{Implementation, PlanBundle};
#[cfg(target_os = "linux")]
use ring::rand::{SecureRandom, SystemRandom};
use serde::Serialize;
use staging::Tree;
use std::{
    fmt,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};
#[cfg(target_os = "linux")]
use std::{fs::OpenOptions, io::Write};

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Invalid(&'static str),
    Unsupported,
    Json(serde_json::Error),
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, Serialize)]
pub struct Config {
    pub image_id: String,
    pub package: String,
    pub cpus: u32,
    pub memory_mib: u32,
    pub pids: u32,
    pub seconds: u64,
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        let id = self
            .image_id
            .strip_prefix("sha256:")
            .ok_or(Error::Invalid("image_id"))?;
        if id.len() != 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || self.package.is_empty()
            || self.package.len() > 80
            || !self.package.as_bytes()[0].is_ascii_alphanumeric()
            || !self
                .package
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || !(1..=4).contains(&self.cpus)
            || !(512..=8192).contains(&self.memory_mib)
            || !(64..=512).contains(&self.pids)
            || !(30..=3600).contains(&self.seconds)
        {
            return Err(Error::Invalid("sandbox_config"));
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub source_revision_claimed: String,
    pub baseline_sha256: String,
    pub candidate_sha256: String,
    pub plan_sha256: String,
    pub implementation_sha256: String,
}

pub struct Approval<'a> {
    pub baseline_sha256: &'a str,
    pub plan_sha256: &'a str,
    pub implementation_sha256: &'a str,
}

fn load<T>(
    path: &Path,
    limit: u64,
    parse: impl FnOnce(&str) -> std::result::Result<T, crate::spec::SpecError>,
) -> Result<T> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > limit {
        return Err(Error::Invalid("evidence_file"));
    }
    let mut text = String::new();
    File::open(path)?
        .take(limit + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > limit {
        return Err(Error::Invalid("evidence_size"));
    }
    parse(&text).map_err(|_| Error::Invalid("invalid_plan_or_implementation"))
}

pub fn load_inputs(plan: &Path, implementation: &Path) -> Result<(PlanBundle, Implementation)> {
    Ok((
        load(plan, 32_768, PlanBundle::from_json)?,
        load(implementation, 262_144, Implementation::from_json)?,
    ))
}

fn inspect_tree(
    tree: &Tree,
    plan: &PlanBundle,
    implementation: &Implementation,
) -> Result<Inspection> {
    let plan_sha256 = plan.digest().map_err(|_| Error::Invalid("plan_digest"))?;
    let implementation_sha256 = implementation
        .digest()
        .map_err(|_| Error::Invalid("implementation_digest"))?;
    tree.validate(plan, implementation, &plan_sha256, &implementation_sha256)?;
    Ok(Inspection {
        source_revision_claimed: plan.revision().into(),
        baseline_sha256: tree.digest(),
        candidate_sha256: tree.candidate(implementation)?.digest(),
        plan_sha256,
        implementation_sha256,
    })
}

/// Digest an explicitly selected, trusted immutable export without executing code.
pub fn baseline_digest(export: &Path) -> Result<String> {
    Ok(Tree::capture(export)?.digest())
}

pub fn inspect(
    export: &Path,
    plan: &PlanBundle,
    implementation: &Implementation,
) -> Result<Inspection> {
    inspect_tree(&Tree::capture(export)?, plan, implementation)
}

pub(crate) fn private_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(path)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(path)?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(&serde_json::to_vec_pretty(value)?)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[derive(Clone, Copy)]
pub(crate) enum Step {
    Scan,
    Build,
    Test,
}
#[cfg(target_os = "linux")]
impl Step {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Scan => "scan",
            Self::Build => "build",
            Self::Test => "test",
        }
    }
}

#[derive(Serialize)]
pub(crate) struct StepResult {
    pub step: &'static str,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub cleanup_confirmed: bool,
    pub success: bool,
    pub elapsed_ms: u64,
}

#[derive(Serialize)]
pub struct Report {
    pub inspection: Inspection,
    pub config: Config,
    pub status: &'static str,
    pub error: Option<String>,
    baseline: Vec<StepResult>,
    candidate: Vec<StepResult>,
    pub production_changed: bool,
    pub approval_granted: bool,
    pub independent_acceptance_verified: bool,
}

#[cfg(target_os = "linux")]
fn run_steps(
    config: &Config,
    tree: &Path,
    prefix: &str,
    results: &mut Vec<StepResult>,
    root: &Path,
) -> Result<bool> {
    for step in [Step::Scan, Step::Build, Step::Test] {
        let name = format!("{prefix}-{}", step.name());
        // Record the container name before launch so an interrupted host
        // process can be investigated without removing unrelated containers.
        write_json(
            &root.join(format!("{name}.intent.json")),
            &serde_json::json!({"container":name,"step":step.name()}),
        )?;
        let result = podman::execute(config, tree, &name, step)?;
        let success = result.success;
        write_json(&root.join(format!("{name}.result.json")), &result)?;
        results.push(result);
        if !success {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(target_os = "linux")]
fn nonce() -> Result<String> {
    use std::fmt::Write as _;
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Error::Invalid("randomness"))?;
    let mut s = String::with_capacity(32);
    for b in bytes {
        write!(&mut s, "{b:02x}").expect("String write");
    }
    Ok(s)
}

/// Run only after the operator explicitly reviewed all three digests and the
/// image/runtime configuration. This is content binding, not authentication.
/// Output is a new private directory outside the trusted immutable export.
pub fn run(
    export: &Path,
    output: &Path,
    plan: &PlanBundle,
    implementation: &Implementation,
    approval: Approval<'_>,
    config: Config,
) -> Result<Report> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (export, output, plan, implementation, approval, config);
        Err(Error::Unsupported)
    }
    #[cfg(target_os = "linux")]
    {
        config.validate()?;
        let root = fs::canonicalize(export)?;
        let tree = Tree::capture(export)?;
        let inspection = inspect_tree(&tree, plan, implementation)?;
        if approval.baseline_sha256 != inspection.baseline_sha256
            || approval.plan_sha256 != inspection.plan_sha256
            || approval.implementation_sha256 != inspection.implementation_sha256
        {
            return Err(Error::Invalid("reviewed_digest_mismatch"));
        }
        let parent = fs::canonicalize(
            output
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        let leaf = output.file_name().ok_or(Error::Invalid("output_path"))?;
        let out = parent.join(leaf);
        if out.starts_with(&root) {
            return Err(Error::Invalid("output_inside_export"));
        }
        private_dir(&out)?;
        let prefix = format!("seaf-{}", nonce()?);
        let mut report = Report {
            inspection,
            config,
            status: "blocked",
            error: None,
            baseline: Vec::new(),
            candidate: Vec::new(),
            production_changed: false,
            approval_granted: false,
            independent_acceptance_verified: false,
        };
        write_json(
            &out.join("manifest.json"),
            &serde_json::json!({"inspection":report.inspection,
            "config":report.config,"container_prefix":prefix,"policy":"seaf-sandbox/1","execution":"rootless_podman"}),
        )?;
        let outcome = (|| -> Result<&'static str> {
            let baseline = out.join("baseline");
            let candidate = out.join("candidate");
            tree.write(&baseline)?;
            tree.candidate(implementation)?.write(&candidate)?;
            if Tree::capture(&baseline)?.digest() != report.inspection.baseline_sha256
                || Tree::capture(&candidate)?.digest() != report.inspection.candidate_sha256
            {
                return Err(Error::Invalid("staging_digest_mismatch"));
            }
            podman::preflight(&out)?;
            if !run_steps(
                &report.config,
                &baseline,
                &format!("{prefix}-base"),
                &mut report.baseline,
                &out,
            )? {
                return Ok("baseline_failed");
            }
            if !run_steps(
                &report.config,
                &candidate,
                &format!("{prefix}-candidate"),
                &mut report.candidate,
                &out,
            )? {
                return Ok("candidate_failed");
            }
            // A malicious test/build can report success; do not certify the
            // generated code or promote it based on process exit status alone.
            Ok("sandbox_commands_completed_review_required")
        })();
        match outcome {
            Ok(status) => report.status = status,
            Err(e) => report.error = Some(e.to_string()),
        }
        write_json(&out.join("report.json"), &report)?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fixture,
        spec::{self, Preparation},
        spec_fixture, Options,
    };
    use seaf_ai_provider::Budget;
    fn fixture_inputs() -> (PlanBundle, Implementation) {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let router = spec_fixture::router();
        let plan = match rt
            .block_on(spec::prepare(
                &router,
                &mut Budget::new(4, 100_000, 0),
                &fixture::snapshot(),
                fixture::OBJECTIVE,
                Options::default(),
            ))
            .unwrap()
        {
            Preparation::Ready(p) => *p,
            _ => panic!("plan"),
        };
        let implm = rt
            .block_on(spec::implement(
                &router,
                &mut Budget::new(3, 100_000, 0),
                &fixture::snapshot(),
                &plan,
                &plan.digest().unwrap(),
                Options::default(),
            ))
            .unwrap();
        (plan, implm)
    }
    fn export() -> crate::tests::TempDir {
        let d = crate::tests::TempDir::new();
        fs::write(
            d.0.join("Cargo.toml"),
            "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(d.0.join("Cargo.lock"), "version = 4").unwrap();
        fs::create_dir(d.0.join("src")).unwrap();
        fs::write(d.0.join(fixture::PATH), fixture::SOURCE).unwrap();
        d
    }
    #[test]
    fn inspection_binds_full_tree_and_detects_tampered_patch() {
        let (p, mut i) = fixture_inputs();
        let d = export();
        let result = inspect(&d.0, &p, &i).unwrap();
        assert_ne!(result.baseline_sha256, result.candidate_sha256);
        assert_eq!(
            fs::read_to_string(d.0.join(fixture::PATH)).unwrap(),
            fixture::SOURCE
        );
        i.patches[0].replacement.push_str("// tampered");
        assert!(inspect(&d.0, &p, &i).is_err());
    }
    #[test]
    fn invalid_config_is_rejected() {
        let mut c = Config {
            image_id: format!("sha256:{}", "a".repeat(64)),
            package: "caro-engine".into(),
            cpus: 2,
            memory_mib: 2048,
            pids: 128,
            seconds: 60,
        };
        assert!(c.validate().is_ok());
        c.image_id = "latest".into();
        assert!(c.validate().is_err());
        c.image_id = format!("sha256:{}", "a".repeat(64));
        c.package = "--workspace".into();
        assert!(c.validate().is_err());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn mismatch_stops_before_creating_output_or_running_podman() {
        let (p, i) = fixture_inputs();
        let d = export();
        let output = crate::tests::TempDir::new();
        let dest = output.0.join("new");
        let config = Config {
            image_id: format!("sha256:{}", "a".repeat(64)),
            package: "fixture".into(),
            cpus: 2,
            memory_mib: 2048,
            pids: 128,
            seconds: 60,
        };
        assert!(run(
            &d.0,
            &dest,
            &p,
            &i,
            Approval {
                baseline_sha256: "bad",
                plan_sha256: &p.digest().unwrap(),
                implementation_sha256: &i.digest().unwrap()
            },
            config
        )
        .is_err());
        assert!(!dest.exists());
    }
}
