//! Local registry, append-only observations and explicit session creation.
//! Private trusted local filesystem, not hostile-writer protection.
use crate::{check, hex, id, sha, Error, Observation, Registry, Result, Selection, MAX_METADATA};
use ring::rand::{SecureRandom, SystemRandom};
use seaf_coding_agent::{evolution::Session, sandbox, Observation as SourceObservation, Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_SAMPLES: usize = 128;
fn private_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(path)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(path)?;
    Ok(())
}
fn fresh(path: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.create_new(true).read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
}
fn sync_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        File::open(path)?.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}
fn directory(path: &Path) -> Result<()> {
    check(fs::symlink_metadata(path)?.is_dir(), "directory_required")
}
fn overlaps(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}
pub fn read_metadata(path: &Path) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path)?;
    check(
        m.is_file() && m.len() <= MAX_METADATA as u64,
        "metadata_file",
    )?;
    let f = File::open(path)?;
    check(f.metadata()?.is_file(), "metadata_file")?;
    let mut b = Vec::new();
    f.take(MAX_METADATA as u64 + 1).read_to_end(&mut b)?;
    check(!b.is_empty() && b.len() <= MAX_METADATA, "metadata_size")?;
    Ok(b)
}
fn absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(Error::Invalid("record_exists")),
        Err(e) => Err(e.into()),
    }
}
fn publish(root: &Path, dest: &Path, bytes: &[u8]) -> Result<()> {
    check(
        !bytes.is_empty() && bytes.len() <= MAX_METADATA,
        "record_size",
    )?;
    let mut rng = [0u8; 16];
    SystemRandom::new()
        .fill(&mut rng)
        .map_err(|_| Error::Invalid("randomness"))?;
    let name = rng.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let tmp = root.join("staging").join(name);
    let mut f = fresh(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::hard_link(&tmp, dest)?;
    sync_dir(dest.parent().ok_or(Error::Invalid("record_parent"))?)?;
    fs::remove_file(&tmp)?;
    sync_dir(&root.join("staging"))?;
    Ok(())
}
fn count(path: &Path, prefix: &str, suffix: &str, is_dir: bool) -> Result<usize> {
    let mut n = 0;
    for entry in fs::read_dir(path)? {
        let e = entry?;
        n += 1;
        check(n <= MAX_SAMPLES, "record_limit")?;
        let name = e
            .file_name()
            .into_string()
            .map_err(|_| Error::Invalid("record_name"))?;
        let valid = name
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(suffix))
            .is_some_and(id);
        let m = fs::symlink_metadata(e.path())?;
        check(
            valid && if is_dir { m.is_dir() } else { m.is_file() },
            "unexpected_record",
        )?;
    }
    Ok(n)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema: String,
    registry_sha256: String,
    observation: Observation,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketBody {
    pub schema: String,
    pub registry_sha256: String,
    pub observation_sha256: String,
    pub application: String,
    pub sample_id: String,
    pub source_revision_claimed: String,
    pub evidence_sha256_claimed: String,
    pub baseline_sha256: String,
    pub observed_sources: Vec<SourceObservation>,
    pub selection: Selection,
    pub observation_independently_verified: bool,
    pub release_eligible: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    pub ticket_sha256: String,
    pub ticket: TicketBody,
}
#[derive(Debug, Serialize)]
pub struct Receipt {
    pub schema: String,
    pub ticket_sha256: String,
    pub registry_sha256: String,
    pub observation_sha256: String,
    pub application: String,
    pub sample_id: String,
    pub session: PathBuf,
    pub session_head_sha256: String,
    pub baseline_sha256: String,
    pub source_revision_claimed: String,
    pub stage: String,
    pub ai_called: bool,
    pub release_eligible: bool,
}
pub struct Hub {
    root: PathBuf,
    _lock: File,
    registry: Registry,
    registry_sha: String,
    poisoned: bool,
}
impl Hub {
    pub fn init(root: &Path, registry_raw: &[u8]) -> Result<Self> {
        let registry = Registry::parse(registry_raw)?;
        let parent = fs::canonicalize(
            root.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?;
        let root = parent.join(root.file_name().ok_or(Error::Invalid("hub_path"))?);
        private_dir(&root)?;
        sync_dir(&parent)?;
        let lock = fresh(&root.join("writer.lock"))?;
        lock.try_lock().map_err(|_| Error::Invalid("hub_busy"))?;
        lock.sync_all()?;
        private_dir(&root.join("staging"))?;
        for a in &registry.applications {
            let app = root.join(format!("app-{}", a.id));
            private_dir(&app)?;
            private_dir(&app.join("observations"))?;
            private_dir(&app.join("runs"))?;
            sync_dir(&app)?;
        }
        sync_dir(&root)?;
        publish(&root, &root.join("registry.json"), registry_raw)?;
        let registry_sha = sha(registry_raw);
        // Completion marker and local policy binding. This is not an external
        // authentication anchor: a hostile writer could replace both files.
        publish(
            &root,
            &root.join("registry.sha256"),
            registry_sha.as_bytes(),
        )?;
        Ok(Self {
            root,
            _lock: lock,
            registry,
            registry_sha,
            poisoned: false,
        })
    }
    pub fn open(root: &Path) -> Result<Self> {
        directory(root)?;
        let root = fs::canonicalize(root)?;
        let p = root.join("writer.lock");
        check(fs::symlink_metadata(&p)?.is_file(), "lock_file")?;
        let lock = OpenOptions::new().read(true).write(true).open(p)?;
        check(lock.metadata()?.is_file(), "lock_file")?;
        lock.try_lock().map_err(|_| Error::Invalid("hub_busy"))?;
        directory(&root.join("staging"))?;
        check(
            fs::read_dir(root.join("staging"))?.next().is_none(),
            "unresolved_staging_intent",
        )?;
        let raw = read_metadata(&root.join("registry.json"))?;
        let registry_sha = sha(&raw);
        check(
            read_metadata(&root.join("registry.sha256"))? == registry_sha.as_bytes(),
            "registry_binding",
        )?;
        let registry = Registry::parse(&raw)?;
        for a in &registry.applications {
            let app = root.join(format!("app-{}", a.id));
            directory(&app)?;
            directory(&app.join("observations"))?;
            directory(&app.join("runs"))?;
            count(&app.join("observations"), "sample-", ".json", false)?;
            count(&app.join("runs"), "run-", "", true)?;
        }
        Ok(Self {
            root,
            _lock: lock,
            registry,
            registry_sha,
            poisoned: false,
        })
    }
    pub fn registry(&self) -> &Registry {
        &self.registry
    }
    fn ready(&self) -> Result<()> {
        check(!self.poisoned, "hub_reopen_required")?;
        check(
            sha(&read_metadata(&self.root.join("registry.json"))?) == self.registry_sha
                && read_metadata(&self.root.join("registry.sha256"))?
                    == self.registry_sha.as_bytes(),
            "registry_changed",
        )
    }
    fn app(&self, app: &str) -> Result<PathBuf> {
        check(id(app), "application_id")?;
        self.registry.app(app)?;
        let p = self.root.join(format!("app-{app}"));
        directory(&p)?;
        Ok(p)
    }
    fn record_path(&self, app: &str, sample: &str) -> Result<PathBuf> {
        check(id(sample), "sample_id")?;
        let p = self.app(app)?.join("observations");
        directory(&p)?;
        Ok(p.join(format!("sample-{sample}.json")))
    }
    fn record(&self, app: &str, sample: &str) -> Result<(Record, String)> {
        self.ready()?;
        let raw = read_metadata(&self.record_path(app, sample)?)?;
        let r: Record = serde_json::from_slice(&raw)?;
        check(
            r.schema == "seaf-sdk-record/1"
                && r.registry_sha256 == self.registry_sha
                && r.observation.application == app
                && r.observation.sample_id == sample,
            "observation_binding",
        )?;
        r.observation.validate(&self.registry)?;
        Ok((r, sha(&raw)))
    }
    pub fn status(&self) -> Result<Value> {
        self.ready()?;
        let mut apps = Vec::new();
        for a in &self.registry.applications {
            let p = self.app(&a.id)?;
            let observations = count(&p.join("observations"), "sample-", ".json", false)?;
            let runs = count(&p.join("runs"), "run-", "", true)?;
            apps.push(
                json!({"id":a.id,"rules":a.rules.len(),"observations":observations,
                "session_attempts":runs,"max_observations":MAX_SAMPLES}),
            );
        }
        Ok(
            json!({"schema":"seaf-sdk-status/1","version":crate::VERSION,"registry_sha256":self.registry_sha,
            "applications":apps,"state_authenticated":false,"automatic_implementation":false,"release_eligible":false}),
        )
    }
    /// Append a validated numeric observation. The evidence hash is an
    /// operator assertion, not a proof of actual measurements.
    pub fn observe(&mut self, raw: &[u8]) -> Result<Value> {
        self.ready()?;
        let o = Observation::parse(raw, &self.registry)?;
        let chosen = self.registry.select(&o)?;
        let path = self.record_path(&o.application, &o.sample_id)?;
        absent(&path)?;
        check(
            count(
                path.parent().ok_or(Error::Invalid("record_parent"))?,
                "sample-",
                ".json",
                false,
            )? < MAX_SAMPLES,
            "observation_capacity",
        )?;
        let rec = Record {
            schema: "seaf-sdk-record/1".into(),
            registry_sha256: self.registry_sha.clone(),
            observation: o,
        };
        let raw = serde_json::to_vec(&rec)?;
        if let Err(e) = publish(&self.root, &path, &raw) {
            self.poisoned = true;
            return Err(e);
        }
        Ok(
            json!({"application":rec.observation.application,"sample_id":rec.observation.sample_id,
            "observation_sha256":sha(&raw),"selection":chosen,"independent_observation_verified":false,
            "session_created":false,"ai_called":false,"release_eligible":false}),
        )
    }
    /// Derive an exact review ticket from a stored observation and immutable
    /// export. Never reads a path supplied by the telemetry record.
    pub fn ticket(&self, app: &str, sample: &str, export: &Path) -> Result<Ticket> {
        let (r, obs_sha) = self.record(app, sample)?;
        let selection = self
            .registry
            .select(&r.observation)?
            .ok_or(Error::Invalid("no_metric_violation"))?;
        directory(export)?;
        let export = fs::canonicalize(export)?;
        check(!overlaps(&export, &self.root), "export_hub_overlap")?;
        let source = Snapshot::capture(
            &export,
            &r.observation.source_revision_claimed,
            &selection.source_paths,
        )
        .map_err(|_| Error::Invalid("source_snapshot"))?;
        let baseline =
            sandbox::baseline_digest(&export).map_err(|_| Error::Invalid("baseline_export"))?;
        let body = TicketBody {
            schema: "seaf-sdk-ticket/1".into(),
            registry_sha256: self.registry_sha.clone(),
            observation_sha256: obs_sha,
            application: app.into(),
            sample_id: sample.into(),
            source_revision_claimed: r.observation.source_revision_claimed,
            evidence_sha256_claimed: r.observation.evidence_sha256_claimed,
            baseline_sha256: baseline,
            observed_sources: source.observations(),
            selection,
            observation_independently_verified: false,
            release_eligible: false,
        };
        let ticket_sha256 = sha(&serde_json::to_vec(&body)?);
        Ok(Ticket {
            ticket_sha256,
            ticket: body,
        })
    }
    /// Only initialize a new Evolution session. No AI, build, test or approval.
    /// A run directory consumes the observation attempt even if interrupted.
    pub fn create_session(
        &mut self,
        app: &str,
        sample: &str,
        export: &Path,
        confirmed: &str,
    ) -> Result<Receipt> {
        check(hex(confirmed, 64), "ticket_digest_format")?;
        let ticket = self.ticket(app, sample, export)?;
        check(ticket.ticket_sha256 == confirmed, "ticket_digest_changed")?;
        let runs = self.app(app)?.join("runs");
        directory(&runs)?;
        check(
            count(&runs, "run-", "", true)? < MAX_SAMPLES,
            "run_capacity",
        )?;
        let run = runs.join(format!("run-{sample}"));
        absent(&run)?;
        private_dir(&run)?;
        sync_dir(&runs)?;
        // Any failure after this point requires manual inspection. Never
        // reuse a run directory or blindly reinitialize an existing session.
        let result = (|| -> Result<Receipt> {
            publish(
                &self.root,
                &run.join("intent.json"),
                &serde_json::to_vec(&ticket)?,
            )?;
            let t = &ticket.ticket;
            let session_path = run.join("session");
            let s = Session::create(
                &session_path,
                export,
                app,
                &t.source_revision_claimed,
                &t.selection.objective,
                &t.selection.source_paths,
            )
            .map_err(|_| Error::Invalid("evolution_init"))?;
            let status = s.status();
            check(
                status["baseline_sha256"] == t.baseline_sha256
                    && status["application"] == app
                    && status["source_revision_claimed"] == t.source_revision_claimed
                    && status["stage"] == "initialized",
                "session_binding",
            )?;
            let receipt = Receipt {
                schema: "seaf-sdk-session/1".into(),
                ticket_sha256: ticket.ticket_sha256.clone(),
                registry_sha256: self.registry_sha.clone(),
                observation_sha256: t.observation_sha256.clone(),
                application: app.into(),
                sample_id: sample.into(),
                session: session_path,
                session_head_sha256: s.head_sha256().into(),
                baseline_sha256: t.baseline_sha256.clone(),
                source_revision_claimed: t.source_revision_claimed.clone(),
                stage: "initialized".into(),
                ai_called: false,
                release_eligible: false,
            };
            publish(
                &self.root,
                &run.join("receipt.json"),
                &serde_json::to_vec(&receipt)?,
            )?;
            Ok(receipt)
        })();
        if result.is_err() {
            self.poisoned = true;
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::{observation, registry};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let mut bytes = [0u8; 16];
            SystemRandom::new().fill(&mut bytes).unwrap();
            let n = bytes.iter().map(|x| format!("{x:02x}")).collect::<String>();
            let p = std::env::temp_dir().join(format!("seaf-sdk-{n}"));
            private_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn export(root: &Path, source: &str) {
        private_dir(root).unwrap();
        let path = root.join(source);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::write(root.join("Cargo.lock"), "version = 4\n").unwrap();
        fs::write(path, "pub fn sample() -> u32 { 1 }\n").unwrap();
    }
    #[test]
    fn two_apps_are_isolated_and_create_only_review_sessions() {
        let d = Temp::new();
        let r = registry();
        let root = d.0.join("hub");
        let mut hub = Hub::init(&root, &serde_json::to_vec(&r).unwrap()).unwrap();
        for (i, a) in r.applications.iter().enumerate() {
            let o = observation(a);
            let raw = serde_json::to_vec(&o).unwrap();
            hub.observe(&raw).unwrap();
            assert!(hub.observe(&raw).is_err());
            let e = d.0.join(format!("export-{i}"));
            export(&e, &a.rules[0].source_paths[0]);
            let ticket = hub.ticket(&a.id, &o.sample_id, &e).unwrap();
            assert!(hub
                .create_session(&a.id, &o.sample_id, &e, &"0".repeat(64))
                .is_err());
            let receipt = hub
                .create_session(&a.id, &o.sample_id, &e, &ticket.ticket_sha256)
                .unwrap();
            assert!(!receipt.ai_called && !receipt.release_eligible);
            assert_eq!(
                Session::open(&receipt.session).unwrap().status()["application"],
                a.id
            );
            assert!(hub
                .create_session(&a.id, &o.sample_id, &e, &ticket.ticket_sha256)
                .is_err());
        }
        drop(hub);
        let hub = Hub::open(&root).unwrap();
        let status = hub.status().unwrap();
        for a in status["applications"].as_array().unwrap() {
            assert_eq!(a["observations"], 1);
            assert_eq!(a["session_attempts"], 1);
        }
    }
    #[test]
    fn policy_binding_and_interrupted_publication_fail_closed() {
        let d = Temp::new();
        let r = registry();
        let root = d.0.join("hub");
        let raw = serde_json::to_vec(&r).unwrap();
        let h = Hub::init(&root, &raw).unwrap();
        drop(h);
        fs::write(root.join("staging").join("partial"), b"incomplete").unwrap();
        assert!(Hub::open(&root).is_err());
        // Test-only simulated operator reconciliation, not an SDK recovery API.
        fs::remove_file(root.join("staging").join("partial")).unwrap();
        let h = Hub::open(&root).unwrap();
        let mut changed = r.clone();
        changed.applications[0].rules[0].threshold = 999;
        fs::write(
            root.join("registry.json"),
            serde_json::to_vec(&changed).unwrap(),
        )
        .unwrap();
        assert!(h.status().is_err());
        drop(h);
        assert!(Hub::open(&root).is_err());
    }
    #[test]
    fn changed_export_and_healthy_metrics_do_not_create_sessions() {
        let d = Temp::new();
        let r = registry();
        let root = d.0.join("hub");
        let mut hub = Hub::init(&root, &serde_json::to_vec(&r).unwrap()).unwrap();
        let app = &r.applications[1];
        let mut o = observation(app);
        let e = d.0.join("export");
        export(&e, &app.rules[0].source_paths[0]);
        o.measurements[0].value = 0;
        hub.observe(&serde_json::to_vec(&o).unwrap()).unwrap();
        assert!(hub.ticket(&app.id, &o.sample_id, &e).is_err());
        o.sample_id = "sample-02".into();
        o.measurements[0].value = 5;
        hub.observe(&serde_json::to_vec(&o).unwrap()).unwrap();
        let t = hub.ticket(&app.id, &o.sample_id, &e).unwrap();
        fs::write(
            e.join(&app.rules[0].source_paths[0]),
            "pub fn sample() -> u32 { 2 }\n",
        )
        .unwrap();
        assert!(hub
            .create_session(&app.id, &o.sample_id, &e, &t.ticket_sha256)
            .is_err());
        assert_eq!(
            hub.status().unwrap()["applications"][1]["session_attempts"],
            0
        );
    }
}
