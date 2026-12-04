//! Version 1 local data ingress. Only this boundary authenticates and validates pushes.
//! The disk lock serializes HTTP, CLI and management; atomic rename publishes a whole batch.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

pub const MAX_BYTES: usize = 65_536;
pub const DEFAULT_TTL: u64 = 30_000;
pub fn now_ms() -> u64 {
    super::scenes::now_ms()
}

#[derive(Debug)]
pub struct Error {
    pub code: u16,
    pub message: &'static str,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;
fn err(code: u16, message: &'static str) -> Error {
    Error { code, message }
}
fn io_error(_: impl std::fmt::Display) -> Error {
    err(500, "External storage unavailable or corrupt")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Number,
    String,
    Boolean,
    Array,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_type: Option<Kind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Number(f64),
    String(String),
    Boolean(bool),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Data {
    Scalar(Scalar),
    Array(Vec<Scalar>),
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Incoming {
    #[serde(rename = "type")]
    pub kind: Kind,
    pub value: Data,
    #[serde(default = "default_ttl")]
    pub ttl_ms: u64,
}
fn default_ttl() -> u64 {
    DEFAULT_TTL
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Push {
    pub values: BTreeMap<String, Incoming>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub value: Data,
    pub received_at_ms: u64,
    pub ttl_ms: u64,
    pub update_id: u64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Application {
    pub name: String,
    pub enabled: bool,
    pub revoked: bool,
    token_hash: String,
    pub fields: BTreeMap<String, Field>,
    pub values: BTreeMap<String, Entry>,
    pub accepted_at: Option<u64>,
    pub update_id: u64,
    // Persisted bucket makes offline CLI obey exactly the HTTP rate limit.
    allowance: f64,
    rate_at: u64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub schema_version: u32,
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub apps: BTreeMap<String, Application>,
    #[serde(default)]
    pub pet_control: PetControl,
}
/// Local management policy, independent of project bindings and application data.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PetControl {
    pub enabled: bool,
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub state_field: String,
    #[serde(default)]
    pub attention_field: Option<String>,
}
#[derive(Serialize)]
pub struct PetStatus {
    #[serde(flatten)]
    pub config: PetControl,
    pub status: &'static str,
    pub state: String,
    pub needs_attention: bool,
    pub source: Option<String>,
    pub updated_at_ms: Option<u64>,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            schema_version: 1,
            generation: 0,
            apps: BTreeMap::new(),
            pet_control: PetControl::default(),
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manage {
    pub action: String,
    pub app_id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub fields: Option<BTreeMap<String, Field>>,
    #[serde(default)]
    pub enabled: Option<bool>,
}
pub fn app_id_valid(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
pub fn key_valid(key: &str) -> bool {
    (1..=64).contains(&key.len())
        && key
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
}

fn hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
fn scalar_kind(value: &Scalar) -> Kind {
    match value {
        Scalar::Number(_) => Kind::Number,
        Scalar::String(_) => Kind::String,
        Scalar::Boolean(_) => Kind::Boolean,
    }
}
fn scalar_valid(value: &Scalar) -> bool {
    match value {
        Scalar::Number(n) => n.is_finite(),
        Scalar::String(s) => {
            s.chars().count() <= 4096
                && !["data:", "http://", "https://"]
                    .iter()
                    .any(|p| s.trim_start().to_ascii_lowercase().starts_with(p))
        }
        Scalar::Boolean(_) => true,
    }
}
pub fn decode(bytes: &[u8]) -> Result<Push> {
    if bytes.len() > MAX_BYTES {
        return Err(err(413, "Request exceeds 64 KiB"));
    }
    serde_json::from_slice(bytes).map_err(|_| err(422, "Invalid typed push JSON"))
}
impl Snapshot {
    pub fn read(dir: &Path) -> Result<Self> {
        let path = dir.join("external/state.json");
        match fs::read(path) {
            Ok(bytes) => {
                let state: Self = serde_json::from_slice(&bytes).map_err(io_error)?;
                if state.schema_version != 1 {
                    return Err(err(500, "Unsupported external state schema"));
                }
                Ok(state)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(io_error(e)),
        }
    }
    pub fn authenticate(&self, token: &str) -> Result<String> {
        if token.len() != 64 {
            return Err(err(401, "Invalid external credential"));
        }
        let digest = hash(token);
        self.apps
            .iter()
            .find(|(_, a)| a.enabled && !a.revoked && a.token_hash == digest)
            .map(|(id, _)| id.clone())
            .ok_or_else(|| err(401, "Invalid external credential"))
    }
    pub fn status(&self, id: &str, now: u64, consumed: u64) -> Value {
        let a = &self.apps[id];
        let fields:BTreeMap<_,_>=a.fields.iter().map(|(key,decl)| {
            let entry=a.values.get(key);
            let status=if !a.enabled||a.revoked||entry.is_none(){"unavailable"}else if now>=entry.unwrap().received_at_ms.saturating_add(entry.unwrap().ttl_ms){"stale"}else{"ok"};
            (key,json!({"declaration":decl,"status":status,"source":format!("external.{id}"),"value":if status=="ok"{entry.map(|e|&e.value)}else{None},"last_value":entry.map(|e|&e.value),"received_at_ms":entry.map(|e|e.received_at_ms),"ttl_ms":entry.map(|e|e.ttl_ms),"update_id":entry.map(|e|e.update_id)}))
        }).collect();
        json!({"app_id":id,"name":a.name,"enabled":a.enabled,"revoked":a.revoked,"fields":fields,"accepted_at":a.accepted_at,"update_id":a.update_id,"consumed_update_id":consumed})
    }
    pub fn insert(&self, values: &mut BTreeMap<String, Value>, now: u64) {
        values.insert("studio.pet_control".into(), serde_json::to_value(self.pet_control_status(now)).unwrap());
        for (id, a) in &self.apps {
            for (key, f) in &a.fields {
                let base = format!("external.{id}.{key}");
                let entry = a.values.get(key);
                let status = if !a.enabled || a.revoked || entry.is_none() {
                    "unavailable"
                } else if now
                    >= entry
                        .unwrap()
                        .received_at_ms
                        .saturating_add(entry.unwrap().ttl_ms)
                {
                    "stale"
                } else {
                    "ok"
                };
                values.insert(
                    base.clone(),
                    if status == "ok" {
                        serde_json::to_value(&entry.unwrap().value).unwrap()
                    } else {
                        Value::Null
                    },
                );
                for (suffix, value) in [
                    ("status", json!(status)),
                    ("source", json!(format!("external.{id}"))),
                    ("updated_at_ms", json!(entry.map(|e| e.received_at_ms))),
                    ("ttl_ms", json!(entry.map(|e| e.ttl_ms))),
                    ("unit", json!(f.unit)),
                    ("update_id", json!(entry.map(|e| e.update_id))),
                ] {
                    values.insert(format!("{base}.{suffix}"), value);
                }
            }
        }
    }
    pub fn set_pet_control(&mut self, config: PetControl) -> Result<Value> {
        if config.enabled {
            let app = self.apps.get(&config.app_id).filter(|a| a.enabled && !a.revoked)
                .ok_or_else(|| err(422, "Choose an enabled external application"))?;
            if app.fields.get(&config.state_field).map(|f| f.kind) != Some(Kind::String)
                || config.attention_field.as_ref().is_some_and(|key| app.fields.get(key).map(|f| f.kind) != Some(Kind::Boolean)) {
                return Err(err(422, "Pet control requires a string state and optional boolean attention field"));
            }
        }
        self.pet_control = config;
        Ok(serde_json::to_value(self.pet_control_status(now_ms())).unwrap())
    }
    pub fn pet_control_status(&self, now: u64) -> PetStatus {
        let config = &self.pet_control;
        let app = self.apps.get(&config.app_id).filter(|a| a.enabled && !a.revoked);
        let entry = app.filter(|a| a.fields.get(&config.state_field).is_some_and(|f| f.kind == Kind::String))
            .and_then(|a| a.values.get(&config.state_field));
        let status = if !config.enabled || entry.is_none() { "unavailable" }
            else if now >= entry.unwrap().received_at_ms.saturating_add(entry.unwrap().ttl_ms) { "stale" }
            else { "ok" };
        let mut state = "idle";
        if status == "ok" {
            if let Data::Scalar(Scalar::String(value)) = &entry.unwrap().value {
                state = match value.as_str() {
                    "thinking" | "running" | "working" | "tool" | "tool_result" | "result" | "reviewing"
                    | "waiting_approval" | "waiting_input" | "completed" | "error" => value,
                    _ => "idle",
                };
            }
        }
        let attention = config.attention_field.as_ref().and_then(|key| app.and_then(|a| a.values.get(key)));
        let needs_attention = state != "idle" && attention.is_some_and(|e|
            now < e.received_at_ms.saturating_add(e.ttl_ms) && matches!(e.value, Data::Scalar(Scalar::Boolean(true))));
        PetStatus { config: config.clone(), status, state: state.into(), needs_attention,
            source: if config.app_id.is_empty() { None } else { Some(format!("external.{}", config.app_id)) },
            updated_at_ms: entry.map(|e| e.received_at_ms) }
    }
    pub fn sources(&self) -> Vec<Value> {
        let mut out = Vec::new();
        for (id, a) in &self.apps {
            for (key, f) in &a.fields {
                let base = format!("external.{id}.{key}");
                out.push(json!({"key":base,"type":f.kind,"unit":f.unit,"element_type":f.element_type,"source":a.name}));
                for (suffix, kind) in [
                    ("status", "string"),
                    ("source", "string"),
                    ("updated_at_ms", "number"),
                    ("ttl_ms", "number"),
                    ("unit", "string"),
                    ("update_id", "number"),
                ] {
                    out.push(json!({"key":format!("{base}.{suffix}"),"type":kind}));
                }
            }
        }
        out
    }
    pub fn manage(&mut self, m: Manage) -> Result<Value> {
        if !app_id_valid(&m.app_id) {
            return Err(err(422, "Invalid app_id"));
        }
        if m.name
            .as_ref()
            .is_some_and(|n| n.trim().is_empty() || n.chars().count() > 80)
        {
            return Err(err(422, "Application name must be 1-80 characters"));
        }
        if let Some(fields) = &m.fields {
            if fields.len() > 64 {
                return Err(err(422, "At most 64 declared fields"));
            }
            for (key, f) in fields {
                let metadata_collision = key.rsplit_once('.').is_some_and(|(base, suffix)| {
                    fields.contains_key(base)
                        && matches!(
                            suffix,
                            "status" | "source" | "updated_at_ms" | "ttl_ms" | "unit" | "update_id"
                        )
                });
                if metadata_collision
                    || !key_valid(key)
                    || (f.kind == Kind::Array) != f.element_type.is_some()
                    || f.element_type == Some(Kind::Array)
                    || f.unit
                        .as_ref()
                        .is_some_and(|u| f.kind != Kind::Number || u.chars().count() > 32)
                {
                    return Err(err(422, "Invalid field declaration or metadata collision"));
                }
            }
        }
        let mut token = None;
        if m.action == "create" {
            if self.apps.contains_key(&m.app_id) {
                return Err(err(409, "Application already exists"));
            }
            let t = (0..32)
                .map(|_| format!("{:02x}", rand::random::<u8>()))
                .collect::<String>();
            self.apps.insert(
                m.app_id.clone(),
                Application {
                    name: m.name.clone().unwrap_or_else(|| m.app_id.clone()),
                    enabled: true,
                    revoked: false,
                    token_hash: hash(&t),
                    fields: m.fields.clone().unwrap_or_default(),
                    values: BTreeMap::new(),
                    accepted_at: None,
                    update_id: 0,
                    allowance: 20.,
                    rate_at: 0,
                },
            );
            token = Some(t);
        } else {
            let a = self
                .apps
                .get_mut(&m.app_id)
                .ok_or_else(|| err(404, "Unknown application"))?;
            match m.action.as_str() {
                "update" => {
                    if let Some(name) = m.name {
                        a.name = name;
                    }
                    if let Some(fields) = m.fields {
                        a.values.retain(|key, _| {
                            fields
                                .get(key)
                                .zip(a.fields.get(key))
                                .is_some_and(|(new, old)| {
                                    new.kind == old.kind
                                        && new.element_type == old.element_type
                                        && new.unit == old.unit
                                })
                        });
                        a.fields = fields;
                    }
                    if let Some(enabled) = m.enabled {
                        a.enabled = enabled;
                        if !enabled {
                            a.values.clear();
                        }
                    }
                }
                "revoke" => {
                    a.revoked = true;
                    a.enabled = false;
                    a.token_hash.clear();
                    a.values.clear();
                }
                "rotate" => {
                    let t = (0..32)
                        .map(|_| format!("{:02x}", rand::random::<u8>()))
                        .collect::<String>();
                    a.token_hash = hash(&t);
                    a.revoked = false;
                    a.values.clear();
                    token = Some(t);
                }
                _ => return Err(err(422, "Unknown management action")),
            }
        }
        Ok(json!({"app_id":m.app_id,"token":token}))
    }
    /// Charge authenticated requests before validation. The nested result lets the
    /// transaction persist rate accounting even when a batch is rejected.
    pub fn request<T>(
        &mut self,
        token: &str,
        expected: Option<&str>,
        now: u64,
        op: impl FnOnce(&mut Self, &str) -> Result<T>,
    ) -> Result<Result<T>> {
        let id = self.authenticate(token)?;
        if expected.is_some_and(|e| e != id) {
            return Err(err(403, "Credential belongs to another application"));
        }
        self.rate(&id, now)?;
        Ok(op(self, &id))
    }
    pub fn push(
        &mut self,
        token: &str,
        expected: Option<&str>,
        push: Push,
        now: u64,
    ) -> Result<Value> {
        self.request(token, expected, now, |s, id| s.write_values(id, push, now))?
    }
    pub fn write_values(&mut self, id: &str, push: Push, now: u64) -> Result<Value> {
        if push.values.is_empty() || push.values.len() > 64 {
            return Err(err(422, "Batch must contain 1-64 fields"));
        }
        let a = &self.apps[id];
        for (key, v) in &push.values {
            let f = a
                .fields
                .get(key)
                .ok_or_else(|| err(403, "Field is not declared for this application"))?;
            let valid = match &v.value {
                Data::Scalar(s) => f.kind == scalar_kind(s) && scalar_valid(s),
                Data::Array(items) => {
                    f.kind == Kind::Array
                        && items.len() <= 256
                        && items
                            .iter()
                            .all(|s| Some(scalar_kind(s)) == f.element_type && scalar_valid(s))
                }
            };
            if v.kind != f.kind || !valid || !(1_000..=86_400_000).contains(&v.ttl_ms) {
                return Err(err(
                    422,
                    "Value type, size or TTL does not match declaration",
                ));
            }
        }
        let update_id = self.generation + 1;
        let a = self.apps.get_mut(id).unwrap();
        for (key, v) in push.values {
            a.values.insert(
                key,
                Entry {
                    value: v.value,
                    received_at_ms: now,
                    ttl_ms: v.ttl_ms,
                    update_id,
                },
            );
        }
        a.accepted_at = Some(now);
        a.update_id = update_id;
        Ok(json!({"accepted_at":now,"update_id":update_id,"app_id":id}))
    }
    pub fn delete(&mut self, token: &str, key: &str, now: u64) -> Result<Value> {
        self.request(token, None, now, |s, id| s.delete_value(id, key, now))?
    }
    pub fn delete_value(&mut self, id: &str, key: &str, now: u64) -> Result<Value> {
        if !self.apps[id].fields.contains_key(key) {
            return Err(err(403, "Field is not declared for this application"));
        }
        let update_id = self.generation + 1;
        let a = self.apps.get_mut(id).unwrap();
        a.values.remove(key);
        a.accepted_at = Some(now);
        a.update_id = update_id;
        Ok(json!({"accepted_at":now,"update_id":update_id,"app_id":id}))
    }
    pub fn rate(&mut self, id: &str, now: u64) -> Result<()> {
        let a = self.apps.get_mut(id).unwrap();
        let available = (a.allowance + now.saturating_sub(a.rate_at) as f64 / 100.).min(20.);
        if available < 1. {
            return Err(err(429, "Application rate limit exceeded"));
        }
        a.allowance = available - 1.;
        a.rate_at = now;
        Ok(())
    }
}

pub fn transaction<T>(
    dir: &Path,
    op: impl FnOnce(&mut Snapshot) -> Result<T>,
) -> Result<(T, Snapshot)> {
    let external = dir.join("external");
    fs::create_dir_all(&external).map_err(io_error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&external, fs::Permissions::from_mode(0o700)).map_err(io_error)?;
    }
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options
        .open(external.join("state.lock"))
        .map_err(io_error)?;
    fs2::FileExt::lock_exclusive(&lock).map_err(io_error)?;
    let mut state = Snapshot::read(dir)?;
    let result = op(&mut state)?;
    state.generation += 1;
    // A single fixed temp name is safe under the same cross-process lock. Interrupted
    // writes leave state.json intact, and the next transaction replaces the temp file.
    let tmp = external.join("state.tmp");
    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp).map_err(io_error)?;
    file.write_all(&serde_json::to_vec(&state).map_err(io_error)?)
        .map_err(io_error)?;
    file.sync_all().map_err(io_error)?;
    fs::rename(tmp, external.join("state.json")).map_err(io_error)?;
    Ok((result, state))
}

pub struct Runtime {
    pub dir: PathBuf,
    state: Mutex<Snapshot>,
    consumed: Mutex<BTreeMap<String, u64>>,
    pub error: Mutex<Option<String>>,
}
impl Runtime {
    pub fn new(dir: PathBuf) -> Result<Self> {
        Ok(Self {
            state: Mutex::new(Snapshot::read(&dir)?),
            dir,
            consumed: Mutex::default(),
            error: Mutex::default(),
        })
    }
    pub fn publish(&self, state: Snapshot) {
        let mut current = self.state.lock().unwrap();
        if state.generation >= current.generation {
            *current = state;
        }
        *self.error.lock().unwrap() = None;
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state.lock().unwrap().clone()
    }
    pub fn consumed(&self, id: &str) -> u64 {
        *self.consumed.lock().unwrap().get(id).unwrap_or(&0)
    }
    pub fn consume(&self, state: &Snapshot) {
        let mut c = self.consumed.lock().unwrap();
        for (id, a) in &state.apps {
            c.insert(id.clone(), a.update_id);
        }
    }
    pub fn watch(
        self: &Arc<Self>,
        stop: Arc<AtomicBool>,
    ) -> std::io::Result<thread::JoinHandle<()>> {
        let runtime = self.clone();
        thread::Builder::new()
            .name("studio-external".into())
            .spawn(move || {
                let mut stamp = None;
                while !stop.load(Ordering::Relaxed) {
                    let next = fs::metadata(runtime.dir.join("external/state.json"))
                        .ok()
                        .and_then(|m| m.modified().ok().map(|t| (t, m.len())));
                    if next != stamp {
                        stamp = next;
                        match Snapshot::read(&runtime.dir) {
                            Ok(s) => {
                                runtime.publish(s);
                            }
                            Err(e) => *runtime.error.lock().unwrap() = Some(e.to_string()),
                        }
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            })
    }
}

/// CLI transport never uses the management token from instance.json.
pub fn cli(args: &[String]) -> anyhow::Result<()> {
    use anyhow::{bail, ensure, Context};
    let mut dir = super::server::default_data_dir();
    let mut app = None;
    let mut token_file = None;
    let mut binding = None;
    let mut kind = None;
    let mut value = None;
    let mut ttl = DEFAULT_TTL;
    let mut stdin = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => dir = args.next().context("--data-dir requires a path")?.into(),
            "--app" => app = Some(args.next().context("--app requires an ID")?.clone()),
            "--token-file" => {
                token_file = Some(PathBuf::from(
                    args.next().context("--token-file requires a path")?,
                ))
            }
            "--binding" => binding = Some(args.next().context("--binding requires a key")?.clone()),
            "--type" => {
                kind = Some(
                    args.next()
                        .context("--type requires number|string|boolean|array")?
                        .clone(),
                )
            }
            "--value" => value = Some(args.next().context("--value requires data")?.clone()),
            "--ttl" => {
                ttl = (args
                    .next()
                    .context("--ttl requires seconds")?
                    .parse::<f64>()?
                    * 1000.) as u64
            }
            "--stdin" => stdin = true,
            "--help" | "-h" => {
                println!("trofeo-studio push --app ID --token-file FILE [--data-dir DIR]\n  --binding external.ID.KEY --type number|string|boolean|array --value VALUE [--ttl SECONDS]\n  --stdin < batch.json\nToken file must be owner-only (0600 on Unix). HTTP is preferred; offline uses the same locked local ingress. Acceptance does not promise display or USB delivery.");
                return Ok(());
            }
            _ => bail!("Unknown push argument"),
        }
    }
    let app = app.context("--app is required")?;
    ensure!(app_id_valid(&app), "Invalid app_id");
    let path = token_file.context("--token-file is required")?;
    let metadata = fs::metadata(&path)?;
    ensure!(
        metadata.is_file() && metadata.len() <= 256,
        "Invalid credential file"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        ensure!(
            metadata.permissions().mode() & 0o077 == 0,
            "Credential file must be owner-only (chmod 600)"
        );
        ensure!(
            fs::metadata(&dir)
                .map(|m| m.uid() == metadata.uid())
                .unwrap_or(true),
            "Credential file must belong to the data directory owner"
        );
    }
    let token = fs::read_to_string(path)?.trim().to_string();
    ensure!(
        token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid credential file"
    );
    let bytes = if stdin {
        ensure!(
            binding.is_none() && kind.is_none() && value.is_none(),
            "--stdin cannot be mixed with single-value options"
        );
        let mut bytes = Vec::new();
        std::io::stdin()
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        bytes
    } else {
        let binding = binding.context("--binding is required")?;
        let prefix = format!("external.{app}.");
        let key = binding
            .strip_prefix(&prefix)
            .context("Binding must belong to --app")?;
        let kind = kind.context("--type is required")?;
        let raw = value.context("--value is required")?;
        let v = if kind == "string" {
            json!(raw)
        } else {
            serde_json::from_str(&raw).context("Invalid JSON value")?
        };
        serde_json::to_vec(&json!({"values":{key:{"type":kind,"value":v,"ttl_ms":ttl}}}))?
    };
    let push = decode(&bytes)?;
    // Authenticate expected app before either transport; only the credential's own
    // namespace can be reached, even if a CLI caller supplies a different --app.
    let state = Snapshot::read(&dir)?;
    ensure!(
        state.authenticate(&token)? == app,
        "403: Credential belongs to another application"
    );
    let info = fs::read(dir.join("instance.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    if let Some(address) = info.as_ref().and_then(|v| v["address"].as_str()) {
        let address: std::net::SocketAddr =
            address.parse().context("Invalid local instance address")?;
        ensure!(
            address.ip() == std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            "Only 127.0.0.1 is allowed"
        );
        match std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)) {
            Ok(mut stream) => {
                stream.set_read_timeout(Some(Duration::from_secs(5)))?;
                stream.set_write_timeout(Some(Duration::from_secs(5)))?;
                write!(stream,"PUT /api/v1/external/values HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",bytes.len())?;
                stream.write_all(&bytes)?;
                let mut response = String::new();
                stream.take(128 * 1024).read_to_string(&mut response)?;
                let status = response.lines().next().unwrap_or("");
                ensure!(
                    status.starts_with("HTTP/1.1 200"),
                    "Push rejected ({status}); no offline replay"
                );
                let body = response
                    .split_once("\r\n\r\n")
                    .context("Incomplete HTTP response; acceptance unknown")?
                    .1;
                let receipt: Value =
                    serde_json::from_str(body).context("Incomplete receipt; acceptance unknown")?;
                ensure!(
                    receipt["accepted_at"].is_u64() && receipt["update_id"].is_u64(),
                    "Invalid receipt; acceptance unknown"
                );
                println!("{receipt}");
                return Ok(());
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.into()),
        }
    }
    let now = now_ms();
    let (receipt, _) = transaction(&dir, |s| {
        s.request(&token, Some(&app), now, |s, id| {
            s.write_values(id, push, now)
        })
    })?;
    let receipt = receipt?;
    println!("{receipt}");
    Ok(())
}
