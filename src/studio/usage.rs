//! Subscription quotas only. This module never reads credentials or sends model requests.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const LUA: &str = include_str!("../../studio-templates/zen/components/subscription_usage.lua");
pub const LIBRARY_FILE: &str = ":builtin/subscription_usage.lua";
pub const PROVIDERS: &[&str] = &[
    "codex",
    "claude",
    "cursor",
    "amp",
    "antigravity",
    "copilot",
    "devin",
    "grok",
    "muse",
    "ollama",
    "opencode",
    "openrouter",
    "zai",
];
// All IDs below were verified in CodexBar's generated docs/provider-ids.md.
// CodexBar-only extensions must never expand OpenUsage's independent contract.
pub const CODEXBAR_PROVIDERS: &[&str] = &[
    "codex", "claude", "cursor", "amp", "antigravity", "copilot", "devin",
    "grok", "muse", "ollama", "opencode", "openrouter", "zai",
    "kimi", "opencodego", "deepseek",
];
const MAX_QUERIES: usize = 1 + PROVIDERS.len() + CODEXBAR_PROVIDERS.len();
const MAX_BYTES: usize = 256 * 1024;
const MAX_LINE: usize = 64 * 1024;
const MAX_WINDOWS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Query {
    pub source: String,
    pub provider: String,
    pub interval: u64,
}
impl Query {
    // SceneVm has already validated stock properties. Custom Lua cannot add commands,
    // paths, URLs or account selectors through this second, process-owning boundary.
    pub fn from_props(props: &BTreeMap<String, Value>) -> Option<Self> {
        let source = props.get("source")?.as_str()?;
        let provider = props.get("provider")?.as_str()?;
        let interval = props.get("refresh_seconds")?.as_f64()?;
        if !["Codex 原生", "OpenUsage", "CodexBar"].contains(&source)
            || !(if source == "CodexBar" { CODEXBAR_PROVIDERS } else { PROVIDERS }).contains(&provider)
            || !interval.is_finite()
            || !(60.0..=3600.0).contains(&interval)
        {
            return None;
        }
        Some(Self {
            source: match source { "OpenUsage" => "openusage", "CodexBar" => "codexbar", _ => "codex_native" }
            .into(),
            provider: if source != "Codex 原生" {
                provider
            } else {
                "codex"
            }
            .into(),
            interval: interval as u64,
        })
    }
    fn key(&self) -> (String, String) {
        (self.source.clone(), self.provider.clone())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Window {
    pub name: String,
    pub duration_minutes: Option<u64>,
    pub used_percent: f64,
    pub remaining_percent: f64,
    pub resets_at: Option<i64>,
    pub reset_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace: Option<Pace>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all="camelCase")]
pub enum PaceStage { OnTrack, SlightlyAhead, Ahead, FarAhead, SlightlyBehind, Behind, FarBehind, #[serde(other)] Unknown }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pace {
    pub expected_used_percent: f64,
    pub delta_percent: f64,
    pub will_last_to_reset: bool,
    pub stage: PaceStage,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all="snake_case")]
pub enum MetricKind { KimiCodePercent, KimiOtherPercent, DeepseekRequests }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Metric { pub kind: MetricKind, pub value: f64, pub account: u8 }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Balance {
    pub name: String,
    pub amount_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_text: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Provider {
    pub source: String,
    pub provider: String,
    pub name: String,
    pub plan: String,
    pub status: String,
    pub message: String,
    pub stale: bool,
    pub fetched_at: Option<i64>,
    pub updated_text: String,
    pub windows: Vec<Window>,
    // Additive and absent for existing sources/snapshots. Monetary balances are
    // not percentage windows; anonymous accounts are displayed separately.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub balances: Vec<Balance>,
    // Only fixed numeric meanings cross this boundary; original detail labels,
    // values, charts, model names and account information never enter the API.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metrics: Vec<Metric>,
}
impl Provider {
    fn waiting(q: &Query) -> Self {
        Self {
            source: q.source.clone(),
            provider: q.provider.clone(),
            name: provider_name(&q.provider).into(),
            plan: "未知套餐".into(),
            status: "waiting".into(),
            message: "等待已应用场景采集；草稿不会查询账号".into(),
            stale: false,
            fetched_at: None,
            updated_text: "尚未更新".into(),
            windows: vec![],
            balances: vec![],
            metrics: vec![],
        }
    }
    fn failure(&mut self, error: Error) {
        self.stale = !self.windows.is_empty() || !self.balances.is_empty();
        self.status = if self.stale { "stale" } else { "unavailable" }.into();
        self.message = error.message().into();
        // Failed polls preserve windows/balances AND the original successful timestamp.
    }
    fn age(&mut self, now: i64, interval: u64) {
        if self
            .fetched_at
            .is_some_and(|at| now.saturating_sub(at) > (interval * 2) as i64)
            && (!self.windows.is_empty() || !self.balances.is_empty())
        {
            self.stale = true;
            self.status = "stale".into();
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    MissingCodex,
    MissingOpenUsage,
    MissingCodexBar,
    UnconfiguredCodexBar,
    Unconfigured,
    Schema,
    NoWindows,
    UnsupportedBalance,
    Process,
    Rpc,
    Timeout,
    Limit,
    Cancelled,
}
impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::MissingCodex => "未找到 Codex CLI；请单独安装并使用 ChatGPT 登录",
            Self::MissingOpenUsage => {
                "未安装 OpenUsage CLI；在 OpenUsage 设置 → Advanced → Command Line 安装"
            }
            Self::MissingCodexBar => "未找到 CodexBar CLI；请在 CodexBar Settings → Advanced → Install CLI 安装",
            Self::UnconfiguredCodexBar => "CodexBar 未提供该提供方额度；请在 CodexBar 自行配置提供方",
            Self::Unconfigured => "OpenUsage 尚无该提供方缓存；请在其 App 添加账号并刷新",
            Self::Schema => "额度数据格式不兼容；需要 Codex app-server、openusage.limits.v2 或 CodexBar usage JSON",
            Self::NoWindows => "未提供有效额度窗口；请确认订阅登录（仅 API Key 不提供订阅额度）",
            Self::UnsupportedBalance => "余额型数据暂不支持：未提供可验证的人民币金额",
            Self::Process => "额度命令执行失败；请检查 CLI 配置与登录状态",
            Self::Rpc => "Codex 未返回订阅额度；请先通过 CLI 使用 ChatGPT 登录（非 API Key）",
            Self::Timeout => "额度查询超时；稍后自动重试",
            Self::Limit => "额度响应超过安全输出限额",
            Self::Cancelled => "数据源已关闭或切换",
        }
    }
}
fn provider_name(id: &str) -> &'static str {
    match id {
        "codex" => "Codex",
        "claude" => "Claude",
        "cursor" => "Cursor",
        "amp" => "Amp",
        "antigravity" => "Antigravity",
        "copilot" => "Copilot",
        "devin" => "Devin",
        "grok" => "Grok",
        "muse" => "Muse",
        "ollama" => "Ollama",
        "opencode" => "OpenCode",
        "openrouter" => "OpenRouter",
        "zai" => "Z.ai",
        "kimi" => "Kimi",
        "opencodego" => "OpenCode Go",
        "deepseek" => "DeepSeek",
        _ => "未知提供方",
    }
}
fn plan_name(raw: Option<&str>) -> String {
    // Plans and display names may contain account labels. Only known product names leave this boundary.
    match raw.unwrap_or("").to_ascii_lowercase().as_str() {
        "free" => "Free",
        "go" => "Go",
        "plus" => "Plus",
        "pro" => "Pro",
        "pro 200" => "Pro 200",
        "pro 100" => "Pro 100",
        "prolite" => "Pro Lite",
        "promax" => "Pro Max",
        "team" => "Team",
        "business" | "self_serve_business_prolite" | "self_serve_business_usage_based" => {
            "Business"
        }
        "enterprise" | "ent26" | "enterprise_cbp_automation" | "enterprise_cbp_usage_based" => {
            "Enterprise"
        }
        "edu" | "edu_plus" | "edu_pro" => "Edu",
        "max" | "max 5x" | "max 20x" => "Max",
        _ => "未知套餐",
    }
    .into()
}
pub fn duration_name(minutes: Option<u64>) -> String {
    match minutes {
        Some(n) if n % 1440 == 0 => format!("{}天", n / 1440),
        Some(n) if n % 60 == 0 => format!("{}小时", n / 60),
        Some(n) => format!("{n}分钟"),
        None => "窗口".into(),
    }
}
fn timestamp(raw: Option<i64>) -> Option<i64> {
    raw.filter(|n| (0..=253402300799).contains(n))
}
fn time_text(at: Option<i64>, missing: &str) -> String {
    at.and_then(|n| chrono::DateTime::from_timestamp(n, 0))
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| missing.into())
}
fn window(used: f64, minutes: Option<u64>, reset: Option<i64>, prefix: &str) -> Option<Window> {
    if !used.is_finite() || !(0.0..=100.0).contains(&used) {
        return None;
    }
    let minutes = minutes.filter(|n| (1..=5_256_000).contains(n));
    let reset = timestamp(reset);
    Some(Window {
        name: format!("{prefix}{}", duration_name(minutes)),
        duration_minutes: minutes,
        used_percent: used,
        remaining_percent: 100.0 - used,
        resets_at: reset,
        reset_text: time_text(reset, "时间未知"),
        pace: None,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeResponse {
    rate_limits: NativeBucket,
    rate_limits_by_limit_id: Option<BTreeMap<String, NativeBucket>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeBucket {
    plan_type: Option<String>,
    limit_id: Option<String>,
    limit_name: Option<String>,
    primary: Option<NativeWindow>,
    secondary: Option<NativeWindow>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeWindow {
    used_percent: f64,
    window_duration_mins: Option<u64>,
    resets_at: Option<i64>,
}

pub fn parse_codex(bytes: &[u8], now: i64) -> Result<Provider, Error> {
    // accountId and every unknown field are skipped by serde, never copied into an internal Value or snapshot.
    if bytes.len() > MAX_BYTES {
        return Err(Error::Limit);
    }
    let response: NativeResponse = serde_json::from_slice(bytes).map_err(|_| Error::Schema)?;
    let q = Query {
        source: "codex_native".into(),
        provider: "codex".into(),
        interval: 300,
    };
    let mut result = Provider::waiting(&q);
    let buckets = match response.rate_limits_by_limit_id {
        Some(b) if !b.is_empty() => b.into_values().take(4).collect(),
        _ => vec![response.rate_limits],
    };
    let multiple = buckets.len() > 1;
    for (index, b) in buckets.into_iter().enumerate() {
        let plan = plan_name(b.plan_type.as_deref());
        if result.plan == "未知套餐" {
            result.plan = plan;
        } else if plan != "未知套餐" && result.plan != plan {
            result.plan = "多套餐".into();
        }
        // primary/secondary are transport slots, not time semantics. Never infer 5h/7d from their names.
        let label = match b.limit_id.as_deref().or(b.limit_name.as_deref()) {
            Some("codex") | Some("Codex") => "Codex".into(),
            Some("codex_spark") | Some("spark") | Some("GPT-5.3-Codex-Spark") => "Spark".into(),
            _ => format!("额度桶{}", index + 1),
        };
        let prefix = if multiple {
            format!("{label} · ")
        } else {
            String::new()
        };
        for w in [b.primary, b.secondary].into_iter().flatten() {
            if let Some(w) = window(w.used_percent, w.window_duration_mins, w.resets_at, &prefix) {
                result.windows.push(w);
            }
        }
    }
    if result.windows.is_empty() {
        return Err(Error::NoWindows);
    }
    result.fetched_at = timestamp(Some(now));
    result.updated_text = time_text(result.fetched_at, "尚未更新");
    result.status = "ok".into();
    result.message = "Codex 官方 app-server · 只读订阅额度".into();
    Ok(result)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenEnvelope {
    schema: String,
    providers: BTreeMap<String, OpenProvider>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenProvider {
    plan: Option<String>,
    fetched_at: Option<String>,
    expires_at: Option<String>,
    #[serde(default)]
    stale: bool,
    resources: BTreeMap<String, OpenResource>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenResource {
    kind: String,
    used: Option<f64>,
    limit: Option<f64>,
    utilization: Option<f64>,
    window_seconds: Option<u64>,
    resets_at: Option<String>,
}
fn iso(raw: Option<&str>) -> Option<i64> {
    raw.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .and_then(|t| timestamp(Some(t.timestamp())))
}

pub fn parse_openusage(bytes: &[u8], provider: &str, now: i64) -> Result<Provider, Error> {
    if !PROVIDERS.contains(&provider) {
        return Err(Error::Schema);
    }
    if bytes.len() > MAX_BYTES {
        return Err(Error::Limit);
    }
    let response: OpenEnvelope = serde_json::from_slice(bytes).map_err(|_| Error::Schema)?;
    if response.schema != "openusage.limits.v2" {
        return Err(Error::Schema);
    }
    let q = Query {
        source: "openusage".into(),
        provider: provider.into(),
        interval: 300,
    };
    let mut result = Provider::waiting(&q);
    let mut count = 0;
    // Keys identify accounts and displayName may contain email. Neither enters Provider.
    for (key, p) in response.providers {
        if key.split('@').next() != Some(provider) {
            continue;
        }
        count += 1;
        if count > 4 {
            break;
        }
        let at = iso(p.fetched_at.as_deref()).filter(|t| *t <= now + 60);
        result.fetched_at = if count == 1 {
            at
        } else {
            result.fetched_at.zip(at).map(|(a, b)| a.min(b))
        };
        result.stale |=
            p.stale || at.is_none() || iso(p.expires_at.as_deref()).is_none_or(|t| t <= now);
        let plan = plan_name(p.plan.as_deref());
        if result.plan == "未知套餐" {
            result.plan = plan;
        } else if plan != "未知套餐" && result.plan != plan {
            result.plan = "多套餐".into();
        }
        for (key, r) in p.resources {
            if result.windows.len() >= MAX_WINDOWS {
                break;
            }
            if r.kind != "consumption" {
                continue;
            }
            let used = match (r.used, r.limit, r.utilization) {
                (Some(u), Some(l), _)
                    if u.is_finite() && l.is_finite() && l > 0.0 && u >= 0.0 && u <= l =>
                {
                    u / l * 100.0
                }
                (_, _, Some(u))
                    if (r.used.is_none() || r.limit.is_none())
                        && u.is_finite()
                        && (0.0..=1.0).contains(&u) =>
                {
                    u * 100.0
                }
                _ => continue,
            };
            let label = match key.as_str() {
                "session" => "会话",
                "weekly" => "每周",
                "monthly" => "每月",
                "spark" => "Spark",
                "sparkWeekly" => "Spark",
                "sonnet" => "Sonnet",
                "fable" => "Fable",
                "totalUsage" => "总用量",
                "premiumCredits" => "高级额度",
                "requests" => "请求",
                _ => "额度",
            };
            let prefix = format!("{} · {label} · ", count);
            if let Some(w) = window(
                used,
                r.window_seconds.map(|s| s / 60),
                iso(r.resets_at.as_deref()),
                &prefix,
            ) {
                result.windows.push(w);
            }
        }
    }
    if count == 0 {
        return Err(Error::Unconfigured);
    }
    if result.windows.is_empty() {
        return Err(Error::NoWindows);
    }
    result.status = if result.stale { "stale" } else { "ok" }.into();
    result.message = "OpenUsage 上次抓取的缓存；此组件不会刷新或启动其 App".into();
    result.updated_text = time_text(result.fetched_at, "采集时间未知");
    Ok(result)
}

// Minimal public usage contract: serde skips identity, account labels, diagnostics,
// raw errors and unknown fields before they can enter a snapshot or an API Value.
#[derive(Deserialize)]
struct BarRow {
    provider: String,
    usage: Option<BarUsage>,
    error: Option<serde::de::IgnoredAny>,
    pace: Option<BarOptional<BarPaces>>,
}
// Supplemental formats are optional and evolve independently of core quotas.
// Keep typed known variants; malformed/legacy payloads are discarded at this
// boundary instead of turning an otherwise valid measurement into a failure.
#[derive(Deserialize)]
#[serde(untagged)]
enum BarOptional<T> { Known(T), Ignored(serde::de::IgnoredAny) }
impl<T> BarOptional<T> { fn value(self)->Option<T> {match self {Self::Known(v)=>Some(v),Self::Ignored(_)=>None}} }
#[derive(Deserialize, Default)]
struct BarPaces { primary: Option<BarPace>, secondary: Option<BarPace>, tertiary: Option<BarPace> }
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
struct BarPace { stage: Option<PaceStage>, expected_used_percent: Option<f64>, delta_percent: Option<f64>, will_last_to_reset: Option<bool> }
#[derive(Deserialize)]
struct BarDetailSection { title: Option<String>, #[serde(default)] rows: Vec<BarDetailRow> }
#[derive(Deserialize)]
struct BarDetailRow { label: Option<String>, value: Option<String>, progress: Option<BarProgress> }
#[derive(Deserialize)]
struct BarProgress { used: f64, total: f64 }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BarUsage {
    primary: Option<BarWindow>,
    secondary: Option<BarWindow>,
    tertiary: Option<BarWindow>,
    #[serde(default)]
    extra_rate_windows: Option<Vec<BarNamedWindow>>,
    updated_at: Option<String>,
    plan_observation: Option<BarPlan>,
    details: Option<BarOptional<Vec<BarDetailSection>>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BarPlan { raw_plan: Option<String> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BarWindow {
    used_percent: Option<f64>,
    window_minutes: Option<u64>,
    resets_at: Option<String>,
    reset_description: Option<String>,
    #[serde(default)]
    is_synthetic_placeholder: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BarNamedWindow {
    window: BarWindow,
    usage_known: Option<bool>,
}

fn balance_text(raw: Option<&str>) -> Option<String> {
    // DeepSeek 0.85.0 exposes its balance in resetDescription. Accept only an
    // anchored CNY amount (optionally followed by a parenthetical breakdown).
    // This function returns only the total; optional paid/granted amounts have
    // a separate exact grammar below. Arbitrary prose/identity is never copied.
    let raw = raw?.strip_prefix('¥')?;
    let amount = raw.split_once(" (").map_or(raw, |(amount, _)| amount);
    if amount.is_empty() || amount.len() > 20 { return None; }
    let (integer, fraction) = amount.split_once('.').map_or((amount, None), |(a,b)| (a,Some(b)));
    if fraction.is_some_and(|f| f.is_empty() || f.len() > 2 || !f.bytes().all(|b| b.is_ascii_digit())) { return None; }
    let groups: Vec<_> = integer.split(',').collect();
    if groups.iter().any(|g| g.is_empty() || !g.bytes().all(|b| b.is_ascii_digit()))
        || (groups.len() > 1 && (groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3))) { return None; }
    Some(format!("¥{amount}"))
}

pub fn parse_codexbar(bytes: &[u8], provider: &str, now: i64) -> Result<Provider, Error> {
    if !CODEXBAR_PROVIDERS.contains(&provider) { return Err(Error::Schema); }
    if bytes.len() > MAX_BYTES { return Err(Error::Limit); }
    let rows: Vec<BarRow> = serde_json::from_slice(bytes).map_err(|_| Error::Schema)?;
    let mut result = Provider::waiting(&Query { source: "codexbar".into(), provider: provider.into(), interval: 300 });
    let mut count = 0;
    let mut failed = false;
    let mut unsupported_balance = false;
    for row in rows.into_iter().filter(|r| r.provider == provider).take(4) {
        count += 1;
        if row.error.is_some() { failed = true; continue; }
        let Some(usage) = row.usage else { failed = true; continue; };
        let at = iso(usage.updated_at.as_deref()).filter(|t| *t <= now.saturating_add(60));
        result.fetched_at = if count == 1 { at } else { result.fetched_at.zip(at).map(|(a,b)| a.min(b)) };
        result.stale |= at.is_none();
        let plan = plan_name(usage.plan_observation.as_ref().and_then(|p| p.raw_plan.as_deref()));
        if result.plan == "未知套餐" { result.plan = plan; }
        else if plan != "未知套餐" && plan != result.plan { result.plan = "多套餐".into(); }
        let metric_start=result.metrics.len();let window_start=result.windows.len();
        // Official details rows are otherwise free text. Admit only these fixed
        // provider/section/row meanings and numeric payloads, never raw strings.
        for section in usage.details.and_then(BarOptional::value).unwrap_or_default().into_iter().take(4) {
            for detail in section.rows.into_iter().take(8) {
                if result.metrics.len() >= 8 { break; }
                let metric = match (provider, section.title.as_deref(), detail.label.as_deref()) {
                    ("kimi", Some("Total usage"), Some(label @ ("Kimi Code" | "Other features"))) => {
                        detail.progress.filter(|p| p.used.is_finite() && p.total.is_finite() && p.total > 0. && p.used >= 0. && p.used <= p.total)
                            .map(|p| (if label == "Kimi Code" {MetricKind::KimiCodePercent} else {MetricKind::KimiOtherPercent},p.used/p.total*100.))
                    },
                    ("deepseek", Some("Usage"), Some("Requests")) => detail.value.as_deref()
                        .filter(|v| !v.is_empty() && v.len() <= 12 && v.bytes().all(|c| c.is_ascii_digit()))
                        .and_then(|v| v.parse::<u64>().ok()).map(|v| (MetricKind::DeepseekRequests,v as f64)),
                    _ => None,
                };
                if let Some((kind,value))=metric {result.metrics.push(Metric {kind,value,account:count});}
            }
        }
        if provider == "deepseek" {
            // Its synthetic 0% lane represents money, never "100% remaining".
            if let Some(amount_text) = usage.primary.as_ref().filter(|w| !w.is_synthetic_placeholder)
                .and_then(|w| balance_text(w.reset_description.as_deref())) {
                let mut paid_text=None;let mut granted_text=None;
                if let Some((_,suffix))=usage.primary.as_ref().and_then(|w|w.reset_description.as_deref()).and_then(|v|v.split_once(" (Paid: ")).filter(|(total,_)|*total==amount_text.as_str()) {
                    if let Some((paid,granted))=suffix.strip_suffix(')').and_then(|v|v.split_once(" / Granted: ")) {
                        let p=balance_text(Some(paid));let g=balance_text(Some(granted));
                        if p.as_deref()==Some(paid) && g.as_deref()==Some(granted) {paid_text=p;granted_text=g;}
                    }
                }
                result.balances.push(Balance { name: format!("账号{count} · 余额"), amount_text, paid_text, granted_text });
            } else { failed = true; unsupported_balance = true; result.metrics.truncate(metric_start); }
            continue;
        }
        // Slots never imply 5h/week. Ignore arbitrary titles/resetDescription and
        // synthetic/usageKnown=false lanes; only measured numeric usage is displayable.
        let pace=row.pace.and_then(BarOptional::value).unwrap_or_default();
        let windows = [(usage.primary,pace.primary),(usage.secondary,pace.secondary),(usage.tertiary,pace.tertiary)].into_iter().filter_map(|(w,p)|w.map(|w|(w,p)))
            .chain(usage.extra_rate_windows.unwrap_or_default().into_iter().filter(|w| w.usage_known != Some(false)).map(|w| (w.window,None)));
        for (index, (w,pace)) in windows.enumerate() {
            if result.windows.len() == MAX_WINDOWS { break; }
            if w.is_synthetic_placeholder { continue; }
            let Some(used) = w.used_percent else { continue; };
            let reset = iso(w.resets_at.as_deref()).filter(|t| *t <= now.saturating_add(5_256_000 * 60));
            if let Some(mut w) = window(used, w.window_minutes, reset, &format!("账号{count} · 窗口{} · ", index+1)) {
                if let Some(BarPace {stage:Some(stage),expected_used_percent:Some(expected),delta_percent:Some(delta),will_last_to_reset:Some(last)})=pace {
                    if stage!=PaceStage::Unknown && expected.is_finite() && (0.0..=100.0).contains(&expected)
                        && delta.is_finite() && (-100.0..=100.0).contains(&delta) && (used-expected-delta).abs()<=0.11 {
                        w.pace=Some(Pace {expected_used_percent:expected,delta_percent:delta,will_last_to_reset:last,stage});
                    }
                }
                result.windows.push(w);
            }
        }
        // Never attach a failed/unrepresented account's optional metrics to a
        // different account's valid quota (including the eight-window cap).
        if result.windows.len()==window_start {result.metrics.truncate(metric_start);}
    }
    if count == 0 { return Err(Error::UnconfiguredCodexBar); }
    if result.windows.is_empty() && result.balances.is_empty() {
        return Err(if unsupported_balance { Error::UnsupportedBalance } else if failed { Error::Process } else { Error::NoWindows });
    }
    result.stale |= failed;
    result.status = if result.stale { "stale" } else { "ok" }.into();
    result.updated_text = time_text(result.fetched_at, "采集时间未知");
    result.message = "CodexBar 官方 CLI；可能刷新数据，复用其配置与缓存".into();
    Ok(result)
}

fn command(q: &Query) -> Result<tokio::process::Command, Error> {
    let codex = q.source == "codex_native";
    let bar = q.source == "codexbar";
    #[cfg(target_os = "macos")]
    let path = (if codex {
        &["/opt/homebrew/bin/codex", "/usr/local/bin/codex"][..]
    } else if bar {
        &["/opt/homebrew/bin/codexbar", "/usr/local/bin/codexbar"][..]
    } else {
        &["/usr/local/bin/openusage"][..]
    })
    .iter()
    .find(|p| std::path::Path::new(p).is_file())
    .copied()
    .ok_or(if codex {
        Error::MissingCodex
    } else if bar {
        Error::MissingCodexBar
    } else {
        Error::MissingOpenUsage
    })?;
    #[cfg(not(target_os = "macos"))]
    let path = {
        if bar { return Err(Error::MissingCodexBar); }
        // Resolve a fixed name ourselves: skip relative PATH entries and the project
        // cwd, and pass an absolute executable to avoid implicit Windows cwd lookup.
        let name = match (codex, cfg!(windows)) {
            (true, true) => "codex.exe",
            (false, true) => "openusage.exe",
            (true, false) => "codex",
            (false, false) => "openusage",
        };
        let cwd = std::env::current_dir().ok();
        std::env::var_os("PATH")
            .into_iter()
            .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
            .filter(|dir| {
                dir.is_absolute()
                    && !cwd
                        .as_ref()
                        .is_some_and(|cwd| cwd.parent().is_some() && dir.starts_with(cwd))
            })
            .map(|dir| dir.join(name))
            .find(|file| file.is_file())
            .ok_or(if codex {
                Error::MissingCodex
            } else if q.source == "codexbar" {
                Error::MissingCodexBar
            } else {
                Error::MissingOpenUsage
            })?
    };
    let mut cmd = tokio::process::Command::new(path);
    if codex {
        cmd.args(["app-server", "--stdio"]);
    } else if bar {
        cmd.args(["usage", "--provider", &q.provider, "--format", "json", "--json-only"]);
    } else {
        cmd.arg(&q.provider);
    }
    // An empty temp cwd prevents project-local instructions/config discovery. CLI owns authentication.
    cmd.current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.as_std_mut().process_group(0);
    }
    Ok(cmd)
}

async fn run_command(
    mut cmd: tokio::process::Command,
    q: &Query,
    timeout: Duration,
    cancelled: impl Fn() -> bool,
) -> Result<Provider, Error> {
    // A lifetime-owned empty cwd prevents project instruction/config discovery.
    // The CLI alone owns credentials; Studio never opens CodexBar's config/cache.
    let workspace = super::pet::WorkDir::new().map_err(|_| Error::Process)?;
    cmd.current_dir(&workspace.0);
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            if q.source == "codex_native" {
                Error::MissingCodex
            } else if q.source == "codexbar" {
                Error::MissingCodexBar
            } else {
                Error::MissingOpenUsage
            }
        } else {
            Error::Process
        }
    })?;
    let pid = child.id();
    let mut stdout = child.stdout.take().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let native = q.source == "codex_native";
    let result = {
        let work = async {
            if native {
                let hello = json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"trofeo-subscription-usage","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}}).to_string()+"\n";
                stdin
                    .write_all(hello.as_bytes())
                    .await
                    .map_err(|_| Error::Process)?;
            } else {
                stdin.shutdown().await.map_err(|_| Error::Process)?;
            }
            let mut all = Vec::new();
            let mut line = Vec::new();
            let mut total = 0;
            let mut lines = 0;
            let mut initialized = false;
            loop {
                let mut buf = [0u8; 8192];
                let n = stdout.read(&mut buf).await.map_err(|_| Error::Process)?;
                total += n;
                if total > MAX_BYTES {
                    return Err(Error::Limit);
                }
                if !native {
                    all.extend_from_slice(&buf[..n]);
                    if n == 0 {
                        let status = child.wait().await.map_err(|_| Error::Process)?;
                        return if status.success() {
                            if q.source == "codexbar" { parse_codexbar(&all, &q.provider, chrono::Utc::now().timestamp()) }
                            else { parse_openusage(&all, &q.provider, chrono::Utc::now().timestamp()) }
                        } else if status.code() == Some(4) || status.code() == Some(2) {
                            Err(if q.source == "codexbar" { Error::UnconfiguredCodexBar } else { Error::Unconfigured })
                        } else {
                            Err(Error::Process)
                        };
                    }
                }
                for byte in &buf[..n] {
                    if *byte != b'\n' {
                        line.push(*byte);
                        if line.len() > MAX_LINE {
                            return Err(Error::Limit);
                        }
                        continue;
                    }
                    lines += 1;
                    if lines > 256 {
                        return Err(Error::Limit);
                    }
                    if native {
                        // Deserialize only RPC envelope metadata; result stays raw until the typed, redacting parser.
                        #[derive(Deserialize)]
                        struct Rpc {
                            id: Option<u64>,
                            result: Option<Box<serde_json::value::RawValue>>,
                            error: Option<serde::de::IgnoredAny>,
                        }
                        let rpc: Rpc = serde_json::from_slice(&line).map_err(|_| Error::Schema)?;
                        if rpc.id == Some(if initialized { 2 } else { 1 }) {
                            if rpc.error.is_some() {
                                return Err(Error::Rpc);
                            }
                            if initialized {
                                return parse_codex(
                                    rpc.result.ok_or(Error::Schema)?.get().as_bytes(),
                                    chrono::Utc::now().timestamp(),
                                );
                            }
                            if rpc.result.is_none() {
                                return Err(Error::Schema);
                            }
                            stdin.write_all(b"{\"method\":\"initialized\"}\n{\"id\":2,\"method\":\"account/rateLimits/read\"}\n").await.map_err(|_| Error::Process)?;
                            initialized = true;
                        }
                    }
                    line.clear();
                }
                if n == 0 {
                    return Err(Error::Process);
                }
            }
        };
        tokio::pin!(work);
        let deadline = tokio::time::sleep(timeout);
        tokio::pin!(deadline);
        let mut cancellation_tick = tokio::time::interval(Duration::from_millis(25));
        let outcome = loop {
            tokio::select! {
                result = &mut work => break result,
                _ = &mut deadline => break Err(Error::Timeout),
                _ = cancellation_tick.tick() => if cancelled() { break Err(Error::Cancelled); },
            }
        };
        outcome
    };
    // No reader threads to strand on a pipe. Kill the process group on Unix (CLI wrappers
    // can spawn the actual binary), reap the direct child on every exit, including success.
    #[cfg(unix)]
    if let Some(pid) = pid {
        unsafe {
            unsafe extern "C" {
                fn kill(pid: i32, signal: i32) -> i32;
            }
            kill(-(pid as i32), 9);
        }
    }
    let _ = child.start_kill();
    let _ = child.wait().await;
    result
}

struct Shared {
    queries: Vec<Query>,
    values: BTreeMap<(String, String), Provider>,
}
pub struct Monitor {
    shared: Arc<Mutex<Shared>>,
    generation: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Monitor {
    pub fn start() -> Self {
        Self::start_with(|q, cancelled| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| Error::Process)?;
            command(q).and_then(|cmd| {
                runtime.block_on(run_command(cmd, q, Duration::from_secs(15), cancelled))
            })
        })
    }
    fn start_with(
        collect: impl Fn(&Query, &dyn Fn() -> bool) -> Result<Provider, Error> + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            queries: vec![],
            values: BTreeMap::new(),
        }));
        let generation = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (s, g, done) = (shared.clone(), generation.clone(), stop.clone());
        let worker = thread::spawn(move || {
            let mut seen = 0;
            let mut due = BTreeMap::new();
            while !done.load(Ordering::Relaxed) {
                let current = g.load(Ordering::Acquire);
                if current != seen {
                    due.clear();
                    seen = current;
                }
                let queries = s.lock().unwrap().queries.clone();
                // One worker owns every child: refreshes and duplicate instances cannot overlap.
                for q in queries {
                    if g.load(Ordering::Acquire) != current || done.load(Ordering::Relaxed) {
                        break;
                    }
                    if due
                        .get(&q.key())
                        .is_some_and(|at: &Instant| *at > Instant::now())
                    {
                        continue;
                    }
                    let result = collect(&q, &|| {
                        done.load(Ordering::Relaxed) || g.load(Ordering::Acquire) != current
                    });
                    let mut shared = s.lock().unwrap();
                    // Selection changes invalidate in-flight work before it can publish old-source data.
                    if g.load(Ordering::Acquire) != current || done.load(Ordering::Relaxed) {
                        break;
                    }
                    match result {
                        Ok(value) => {
                            shared.values.insert(q.key(), value);
                        }
                        Err(e) => {
                            shared
                                .values
                                .entry(q.key())
                                .or_insert_with(|| Provider::waiting(&q))
                                .failure(e);
                        }
                    }
                    due.insert(q.key(), Instant::now() + Duration::from_secs(q.interval));
                }
                thread::sleep(Duration::from_millis(25));
            }
        });
        Self {
            shared,
            generation,
            stop,
            thread: Some(worker),
        }
    }
    pub fn set_queries(&self, queries: Vec<Query>) {
        let mut unique: BTreeMap<(String, String), Query> = BTreeMap::new();
        for q in queries {
            unique
                .entry(q.key())
                .and_modify(|old| old.interval = old.interval.min(q.interval))
                .or_insert(q);
        }
        let queries: Vec<_> = unique.into_values().take(MAX_QUERIES).collect();
        let mut s = self.shared.lock().unwrap();
        if s.queries != queries {
            s.values
                .retain(|key, _| queries.iter().any(|q| &q.key() == key));
            s.queries = queries;
            self.generation.fetch_add(1, Ordering::Release);
        }
    }
    pub fn current(&self) -> Value {
        let s = self.shared.lock().unwrap();
        json!(s
            .queries
            .iter()
            .map(|q| {
                let mut p = s
                    .values
                    .get(&q.key())
                    .cloned()
                    .unwrap_or_else(|| Provider::waiting(q));
                p.age(chrono::Utc::now().timestamp(), q.interval);
                p
            })
            .collect::<Vec<_>>())
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn query() -> Query {
        Query {
            source: "codex_native".into(),
            provider: "codex".into(),
            interval: 300,
        }
    }
    fn native() -> Vec<u8> {
        // Entirely fictional. Matches the locally exported CLI 0.172.0 response shape.
        serde_json::to_vec(&json!({"accountId":"FICTIONAL-ACCOUNT-NEVER-OUTPUT", "ordinaryUsageAllowed":true,
            "rateLimits":{"planType":"plus","limitId":"codex","primary":{"usedPercent":24,"windowDurationMins":300,"resetsAt":2000000000},"secondary":{"usedPercent":65,"windowDurationMins":10080,"resetsAt":2000100000}},
            "rateLimitsByLimitId":null,"rateLimitResetCredits":{"availableCount":0},"unknown":{"email":"fictional@example.invalid"}})).unwrap()
    }
    #[test]
    fn official_shape_redacts_identity_and_calculates_dynamic_windows() {
        let p = parse_codex(&native(), 1900000000).unwrap();
        assert_eq!(p.plan, "Plus");
        assert_eq!(p.windows[0].remaining_percent, 76.0);
        assert_eq!(p.windows[0].name, "5小时");
        assert_eq!(p.windows[1].name, "7天");
        let output = serde_json::to_string(&p).unwrap();
        for forbidden in [
            "accountId",
            "FICTIONAL-ACCOUNT",
            "fictional@example.invalid",
            "unknown",
        ] {
            assert!(!output.contains(forbidden));
        }
        assert_eq!(duration_name(Some(43200)), "30天");
        assert_eq!(duration_name(Some(37)), "37分钟");
        let mut j: Value = serde_json::from_slice(&native()).unwrap();
        j["rateLimitsByLimitId"] = json!({"codex":{"planType":"plus","primary":{"usedPercent":30,"windowDurationMins":10080}},"private-fictional-id":{"planType":"future-plan-PRIVATE","limitName":"fictional@example.invalid","secondary":{"usedPercent":80,"windowDurationMins":37}}});
        let p = parse_codex(&serde_json::to_vec(&j).unwrap(), 1900000000).unwrap();
        assert_eq!(p.windows.len(), 2);
        assert!(p.windows[0].name.contains("7天"));
        assert!(p.windows[1].name.contains("37分钟"));
        assert_eq!(p.plan, "Plus");
        let out = serde_json::to_string(&p).unwrap();
        assert!(!out.contains("PRIVATE") && !out.contains("fictional"));
    }
    #[test]
    fn sparse_future_invalid_and_no_windows_never_invent_percentages() {
        for bytes in [
            br#"{}"#.as_slice(),
            br#"{"rateLimits":{"primary":{"windowDurationMins":300}}}"#,
            br#"{"rateLimits":{"primary":{"usedPercent":"90"}}}"#,
        ] {
            assert_eq!(parse_codex(bytes, 0), Err(Error::Schema));
        }
        for used in [-1, 101] {
            let b = json!({"rateLimits":{"primary":{"usedPercent":used}}});
            assert_eq!(
                parse_codex(&serde_json::to_vec(&b).unwrap(), 0),
                Err(Error::NoWindows)
            );
        }
        assert_eq!(
            parse_codex(br#"{"rateLimits":{}}"#, 0),
            Err(Error::NoWindows)
        );
        let p=parse_codex(br#"{"rateLimits":{"primary":null,"secondary":{"usedPercent":0},"planType":"new-plan"}}"#,0).unwrap();
        assert_eq!(p.plan, "未知套餐");
        assert_eq!(p.windows[0].name, "窗口");
        assert_eq!(p.windows[0].remaining_percent, 100.0);
        assert_eq!(p.windows[0].resets_at, None);
        let p=parse_codex(br#"{"rateLimits":{"secondary":{"usedPercent":100,"windowDurationMins":43200,"resetsAt":-20}}}"#,0).unwrap();
        assert_eq!(p.windows[0].remaining_percent, 0.0);
        assert_eq!(p.windows[0].name, "30天");
        assert_eq!(p.windows[0].resets_at, None);
        assert_eq!(
            parse_codex(&vec![b' '; MAX_BYTES + 1], 0),
            Err(Error::Limit)
        );
    }
    fn open() -> Value {
        json!({"schema":"openusage.limits.v2","providers":{"claude@FICTIONAL-ID":{"displayName":"Claude · fictional@example.invalid","plan":"Pro 200","fetchedAt":"2030-03-17T17:46:40Z","expiresAt":"2030-03-17T17:56:40Z","stale":false,"resources":{"session":{"kind":"consumption","used":21,"limit":60,"utilization":0.35,"windowSeconds":18000,"resetsAt":"2030-03-17T20:00:00Z"},"credits":{"kind":"balance","available":821}}}}})
    }
    #[test]
    fn openusage_v2_filters_accounts_and_discards_labels_with_bounded_consumption() {
        let p =
            parse_openusage(&serde_json::to_vec(&open()).unwrap(), "claude", 1900000000).unwrap();
        assert_eq!(p.windows.len(), 1);
        assert_eq!(p.windows[0].used_percent, 35.0);
        assert_eq!(p.windows[0].remaining_percent, 65.0);
        assert_eq!(p.name, "Claude");
        assert!(!p.stale);
        assert!(p.windows[0].name.contains("5小时"));
        let out = serde_json::to_string(&p).unwrap();
        for text in [
            "FICTIONAL-ID",
            "displayName",
            "fictional@example.invalid",
            "claude@",
        ] {
            assert!(!out.contains(text));
        }
        assert_eq!(
            parse_openusage(&serde_json::to_vec(&open()).unwrap(), "codex", 1900000000),
            Err(Error::Unconfigured)
        );
        let mut j = open();
        j["schema"] = json!("openusage.limits.v1");
        assert_eq!(
            parse_openusage(&serde_json::to_vec(&j).unwrap(), "claude", 0),
            Err(Error::Schema)
        );
        j = open();
        j["providers"]["claude@FICTIONAL-ID"]["expiresAt"] = json!("2000-01-01T00:00:00Z");
        assert!(
            parse_openusage(&serde_json::to_vec(&j).unwrap(), "claude", 1900000000)
                .unwrap()
                .stale
        );
        j = open();
        j["providers"]["claude@FICTIONAL-ID"]["resources"]["session"] =
            json!({"kind":"consumption","used":9});
        assert_eq!(
            parse_openusage(&serde_json::to_vec(&j).unwrap(), "claude", 0),
            Err(Error::NoWindows)
        );
    }
    #[test]
    fn last_success_survives_repeated_errors_and_ages_without_timestamp_fabrication() {
        let mut p = parse_codex(&native(), 1900000000).unwrap();
        let before = p.clone();
        for error in [Error::Timeout, Error::Limit, Error::Rpc] {
            p.failure(error);
            assert_eq!(p.windows, before.windows);
            assert_eq!(p.fetched_at, before.fetched_at);
            assert!(p.stale);
        }
        let mut p = before;
        p.age(1900000601, 300);
        assert!(p.stale);
        assert_eq!(p.status, "stale");
        let mut p = Provider::waiting(&query());
        p.failure(Error::Rpc);
        assert!(p.windows.is_empty() && p.fetched_at.is_none() && !p.stale);
    }
    fn until(f: impl Fn() -> bool) {
        let start = Instant::now();
        while !f() {
            assert!(start.elapsed() < Duration::from_secs(3));
            thread::sleep(Duration::from_millis(10));
        }
    }
    #[test]
    fn monitor_is_lazy_deduplicates_and_cancels_old_results_and_cleans_up() {
        let calls = Arc::new(AtomicU64::new(0));
        let active = Arc::new(AtomicU64::new(0));
        let (c, a) = (calls.clone(), active.clone());
        let monitor = Monitor::start_with(move |q, cancel| {
            c.fetch_add(1, Ordering::Relaxed);
            assert_eq!(a.fetch_add(1, Ordering::Relaxed), 0);
            if q.provider == "codex" {
                while !cancel() {
                    thread::sleep(Duration::from_millis(5));
                }
            }
            a.fetch_sub(1, Ordering::Relaxed);
            let mut p = parse_codex(&native(), 1900000000).unwrap();
            p.provider = q.provider.clone();
            p.source = q.source.clone();
            Ok(p)
        });
        thread::sleep(Duration::from_millis(60));
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        monitor.set_queries(vec![query(), query()]);
        until(|| calls.load(Ordering::Relaxed) == 1);
        for _ in 0..10 {
            monitor.set_queries(vec![query(), query()]);
        }
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        let mut next = query();
        next.source = "openusage".into();
        next.provider = "claude".into();
        monitor.set_queries(vec![next]);
        until(|| {
            monitor.current()[0]["provider"] == "claude"
                && monitor.current()[0]["windows"]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
        });
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert!(!monitor.current().to_string().contains("codex_native"));
        monitor.set_queries(vec![]);
        assert_eq!(monitor.current(), json!([]));
        drop(monitor);
        assert_eq!(active.load(Ordering::Relaxed), 0);
    }
    fn fixture_cmd(code: &str) -> tokio::process::Command {
        let mut cmd = tokio::process::Command::new("/usr/bin/python3");
        cmd.args(["-u", "-c", code])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.as_std_mut().process_group(0);
        }
        cmd
    }
    #[test]
    fn synthetic_subprocess_handshake_errors_timeout_and_output_budgets() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let code=format!("import json,sys,time\na=json.loads(sys.stdin.readline());assert a['method']=='initialize' and a['params']['capabilities']['experimentalApi']\nprint(json.dumps({{'id':1,'result':{{}}}}),flush=True)\na=json.loads(sys.stdin.readline());assert a['method']=='initialized'\na=json.loads(sys.stdin.readline());assert a['method']=='account/rateLimits/read'\nprint(json.dumps({{'id':2,'result':json.loads({:?})}}),flush=True)\ntime.sleep(5)",String::from_utf8(native()).unwrap());
        let p = rt
            .block_on(run_command(
                fixture_cmd(&code),
                &query(),
                Duration::from_secs(2),
                || false,
            ))
            .unwrap();
        assert_eq!(p.windows.len(), 2);
        for (code, expected) in [
            ("import time; time.sleep(5)", Error::Timeout),
            ("print('x'*65537)", Error::Limit),
            ("print('x\\n'*257)", Error::Schema),
            (
                "print('{\\\"id\\\":1,\\\"error\\\":{\\\"message\\\":\\\"FICTIONAL-SECRET\\\"}}')",
                Error::Rpc,
            ),
            ("import sys; sys.exit(3)", Error::Process),
        ] {
            assert_eq!(
                rt.block_on(run_command(
                    fixture_cmd(code),
                    &query(),
                    Duration::from_millis(250),
                    || false
                )),
                Err(expected)
            );
        }
        let mut q = query();
        q.source = "openusage".into();
        q.provider = "claude".into();
        assert_eq!(
            rt.block_on(run_command(
                fixture_cmd("print(('x'*32000+'\\n')*9)"),
                &q,
                Duration::from_secs(2),
                || false
            )),
            Err(Error::Limit)
        );
        assert_eq!(
            rt.block_on(run_command(
                fixture_cmd("print('x\\n'*257)"),
                &q,
                Duration::from_secs(2),
                || false
            )),
            Err(Error::Limit)
        );
        let code = format!("print({:?})", serde_json::to_string(&open()).unwrap());
        assert!(rt
            .block_on(run_command(
                fixture_cmd(&code),
                &q,
                Duration::from_secs(2),
                || false
            ))
            .is_ok());
        assert_eq!(
            rt.block_on(run_command(
                fixture_cmd("import time; time.sleep(5)"),
                &q,
                Duration::from_secs(2),
                || true
            )),
            Err(Error::Cancelled)
        );
        // A slow but continuously readable pipe must not reset the cancellation timer.
        let start = Instant::now();
        assert_eq!(rt.block_on(run_command(fixture_cmd("import sys,time\nfor _ in range(200):\n sys.stdout.write(' ');sys.stdout.flush();time.sleep(0.01)"), &q, Duration::from_secs(2), || start.elapsed()>=Duration::from_millis(90))),Err(Error::Cancelled));
        assert!(start.elapsed() < Duration::from_millis(800));
    }
    fn bar() -> Value {
        json!([{"provider":"claude","source":"oauth","account":"fictional@example.invalid","displayName":"PRIVATE-LABEL","usage":{"updatedAt":"2030-03-17T17:46:40Z","identity":{"accountID":"PRIVATE-ID","accountEmail":"fictional@example.invalid"},"planObservation":{"rawPlan":"pro","source":"usage_response","observedAt":"2030-03-17T17:46:40Z"},"primary":{"usedPercent":27,"windowMinutes":300,"resetsAt":"2030-03-17T20:00:00Z","resetDescription":"PRIVATE-TEXT"},"secondary":{"usedPercent":78,"windowMinutes":10080},"extraRateWindows":null}}])
    }
    #[test]
    fn codexbar_public_schema_windows_anonymous_accounts_and_privacy() {
        let mut rows=bar();
        let mut other=rows[0].clone();other["account"]=json!("PRIVATE-SECOND");other["usage"]["primary"]["usedPercent"]=json!(45);
        rows.as_array_mut().unwrap().push(other);
        let p=parse_codexbar(&serde_json::to_vec(&rows).unwrap(),"claude",1900000000).unwrap();
        assert_eq!(p.source,"codexbar");assert_eq!(p.name,"Claude");assert_eq!(p.plan,"Pro");
        assert_eq!(p.windows.len(),4);assert_eq!(p.windows[0].used_percent,27.);
        assert_eq!(p.windows[0].remaining_percent,73.);assert!(p.windows[0].name.contains("5小时"));
        assert!(p.windows[2].name.starts_with("账号2"));assert!(!p.stale);
        assert_eq!(p.fetched_at,Some(1900000000));
        let output=serde_json::to_string(&p).unwrap();
        for secret in ["PRIVATE", "fictional@", "accountID", "accountEmail", "displayName", "resetDescription", "oauth"] {assert!(!output.contains(secret));}
        for window in &p.windows {assert_eq!(window.used_percent+window.remaining_percent,100.);}
        // Only the provider's raw plan identifier has plan semantics; labels and
        // loginMethod are not evidence of a subscription tier.
        let mut rows=bar();rows[0]["usage"]["planObservation"]=Value::Null;
        rows[0]["usage"]["loginMethod"]=json!("Pro PRIVATE-LABEL");
        assert_eq!(parse_codexbar(&serde_json::to_vec(&rows).unwrap(),"claude",1900000000).unwrap().plan,"未知套餐");
    }
    #[test]
    fn codexbar_sparse_invalid_placeholder_unknown_and_bounded_windows() {
        for raw in [br#"{}"#.as_slice(),br#"[{"provider":"claude","usage":{"primary":{"usedPercent":"27"}}}]"#] {
            assert_eq!(parse_codexbar(raw,"claude",1900000000),Err(Error::Schema));
        }
        assert_eq!(parse_codexbar(b"[]","claude",1900000000),Err(Error::UnconfiguredCodexBar));
        assert_eq!(parse_codexbar(&vec![b' ';MAX_BYTES+1],"claude",0),Err(Error::Limit));
        assert_eq!(parse_codexbar(b"[]","claude@private",0),Err(Error::Schema));
        for primary in [json!({}),json!({"usedPercent":-1}),json!({"usedPercent":101}),json!({"usedPercent":0,"isSyntheticPlaceholder":true})] {
            let rows=json!([{"provider":"claude","usage":{"primary":primary}}]);
            assert_eq!(parse_codexbar(&serde_json::to_vec(&rows).unwrap(),"claude",1900000000),Err(Error::NoWindows));
        }
        let rows=json!([{"provider":"claude","usage":{"updatedAt":"9999-01-01T00:00:00Z","primary":{"usedPercent":5,"resetsAt":"9999-01-01T00:00:00Z"},"extraRateWindows":[{"usageKnown":false,"window":{"usedPercent":100}}]}}]);
        let p=parse_codexbar(&serde_json::to_vec(&rows).unwrap(),"claude",1900000000).unwrap();
        assert!(p.stale);assert_eq!(p.fetched_at,None);assert_eq!(p.windows.len(),1);
        assert_eq!(p.windows[0].duration_minutes,None);assert_eq!(p.windows[0].resets_at,None);
        let mut rows=bar();rows[0]["usage"]["extraRateWindows"]=json!((0..20).map(|_|json!({"id":"PRIVATE-ID","title":"PRIVATE-LABEL","window":{"usedPercent":13,"windowMinutes":37}})).collect::<Vec<_>>());
        assert_eq!(parse_codexbar(&serde_json::to_vec(&rows).unwrap(),"claude",1900000000).unwrap().windows.len(),8);
    }
    #[test]
    fn codexbar_only_extensions_do_not_expand_openusage_or_native_queries() {
        assert_eq!(PROVIDERS.len(),13);
        assert_eq!(CODEXBAR_PROVIDERS.len(),16);
        assert_eq!(MAX_QUERIES,30);
        for source in ["Codex 原生","OpenUsage","CodexBar"] {
            for provider in CODEXBAR_PROVIDERS {
                let props=BTreeMap::from([("source".into(),json!(source)),("provider".into(),json!(provider)),("refresh_seconds".into(),json!(3600))]);
                assert_eq!(Query::from_props(&props).is_some(),source=="CodexBar" || PROVIDERS.contains(provider));
            }
        }
        for provider in ["kimi","opencodego","deepseek"] {
            assert_eq!(parse_openusage(b"{}",provider,1900000000),Err(Error::Schema));
        }
        // No new optional field changes the existing normalized sources.
        assert!(!serde_json::to_string(&parse_codex(&native(),1900000000).unwrap()).unwrap().contains("balances"));
    }
    #[test]
    fn codexbar_kimi_opencodego_missing_reset_extra_without_usage_known_and_privacy() {
        for provider in ["kimi","opencodego"] {
            let primary=if provider=="kimi" {json!({"usedPercent":0,"windowMinutes":10080,"resetsAt":"2030-03-18T00:00:00Z"})}
                else {json!({"usedPercent":0,"windowMinutes":300})};
            let mut raw=json!([{"provider":provider,"source":"PRIVATE-COOKIE","account":"FICTIONAL@example.invalid","displayName":"PRIVATE","usage":{
                "identity":{"accountID":"PRIVATE","email":"FICTIONAL@example.invalid"},"updatedAt":"2030-03-17T17:46:40Z",
                "rateWindowLabels":{"primary":"PRIVATE"},"details":{"Usage":"PRIVATE","API keys":99},
                "primary":primary,"secondary":{"usedPercent":0.83,"windowMinutes":10080,"resetsAt":"2030-03-18T00:00:00Z"},
                "tertiary":if provider=="kimi" {Value::Null} else {json!({"usedPercent":2.37,"windowMinutes":43200,"resetsAt":"2030-03-18T00:00:00Z"})},
                "extraRateWindows":[{"title":"PRIVATE","window":if provider=="kimi" {json!({"usedPercent":82.33,"windowMinutes":43200,"resetsAt":"2030-03-18T00:00:00Z"})} else {json!({"usedPercent":0,"resetsAt":"2030-03-18T00:00:00Z"})}}]}}]);
            let p=parse_codexbar(&serde_json::to_vec(&raw).unwrap(),provider,1900000000).unwrap();
            assert_eq!(p.windows.len(),if provider=="kimi" {3} else {4});
            assert_eq!(p.status,"ok");assert!(p.balances.is_empty());
            assert_eq!(p.windows.last().unwrap().used_percent,if provider=="kimi" {82.33} else {0.});
            if provider=="opencodego" {assert_eq!(p.windows[0].resets_at,None);assert_eq!(p.windows[3].duration_minutes,None);}
            for w in &p.windows {assert_eq!(w.remaining_percent,100.-w.used_percent);}
            let output=serde_json::to_string(&p).unwrap().to_lowercase();
            for secret in ["private","fictional","accountid","email","identity","displayname","ratewindowlabels","details","api keys","@"] {assert!(!output.contains(secret));}
            raw[0]["usage"]["extraRateWindows"]=json!((0..20).map(|_|json!({"window":{"usedPercent":12}})).collect::<Vec<_>>());
            assert_eq!(parse_codexbar(&serde_json::to_vec(&raw).unwrap(),provider,1900000000).unwrap().windows.len(),8);
            raw[0]["usage"]["primary"]["usedPercent"]=json!(101);
            raw[0]["usage"]["secondary"]["usedPercent"]=json!(-1);
            raw[0]["usage"]["tertiary"]=Value::Null;
            raw[0]["usage"]["extraRateWindows"]=json!([]);
            assert_eq!(parse_codexbar(&serde_json::to_vec(&raw).unwrap(),provider,1900000000),Err(Error::NoWindows));
        }
    }
    #[test]
    fn codexbar_deepseek_strict_balance_anonymous_accounts_privacy_and_stale() {
        let row=json!({"provider":"deepseek","account":"FICTIONAL@example.invalid","displayName":"PRIVATE","usage":{
            "updatedAt":"2030-03-17T17:46:40Z","identity":{"accountID":"PRIVATE","email":"FICTIONAL@example.invalid"},
            "primary":{"usedPercent":0,"resetDescription":"¥23.45 (Paid: ¥20.00 / Granted: ¥3.45; PRIVATE@example.invalid Bearer SECRET)"},
            "rateWindowLabels":{"primary":"Balance PRIVATE"},"details":{"Usage":"PRIVATE","Spend":99,"API keys":17}}});
        let p=parse_codexbar(&serde_json::to_vec(&json!([row.clone()])).unwrap(),"deepseek",1900000000).unwrap();
        assert_eq!(p.status,"ok");assert!(p.windows.is_empty());assert_eq!(p.balances[0].amount_text,"¥23.45");
        let output=serde_json::to_string(&p).unwrap().to_lowercase();
        for secret in ["private","fictional","paid","granted","bearer","accountid","email","identity","displayname","resetdescription","ratewindowlabels","details","api keys","%","@"] {assert!(!output.contains(secret));}
        let accounts=parse_codexbar(&serde_json::to_vec(&vec![row.clone();7]).unwrap(),"deepseek",1900000000).unwrap();
        assert_eq!(accounts.balances.len(),4);assert_eq!(accounts.balances[3].name,"账号4 · 余额");
        for valid in ["¥0","¥0.00","¥1,234.56","¥23.45 (PRIVATE)"] {assert!(balance_text(Some(valid)).is_some());}
        for invalid in ["","¥","CNY23.45","PRIVATE ¥23.45","¥-23.45","¥NaN","¥1,2.34","¥1.234","¥23.45@example.invalid","¥23.45 PRIVATE","¥1.2.3"] {
            let mut raw=row.clone();raw["usage"]["primary"]["resetDescription"]=json!(invalid);
            assert_eq!(parse_codexbar(&serde_json::to_vec(&json!([raw])).unwrap(),"deepseek",1900000000),Err(Error::UnsupportedBalance));
        }
        let mut missing=row;missing["usage"]["primary"]["resetDescription"]=Value::Null;
        assert_eq!(parse_codexbar(&serde_json::to_vec(&json!([missing])).unwrap(),"deepseek",1900000000),Err(Error::UnsupportedBalance));
        assert_eq!(parse_codexbar(br#"[{"provider":"deepseek","error":{"message":"PRIVATE"}}]"#,"deepseek",1900000000),Err(Error::Process));
        for error in [Error::Timeout,Error::Cancelled,Error::Process,Error::UnsupportedBalance] {
            let mut stale=p.clone();stale.failure(error);assert!(stale.stale);assert_eq!(stale.status,"stale");
            assert_eq!(stale.balances,p.balances);assert_eq!(stale.fetched_at,p.fetched_at);assert!(stale.windows.is_empty());
        }
        let mut stale=p;stale.age(1900000601,300);assert!(stale.stale);assert_eq!(stale.status,"stale");
    }

    #[test]
    fn codexbar_optional_pace_metrics_and_breakdown_are_typed_bounded_and_private() {
        let raw=json!([{"provider":"kimi","account":"PRIVATE@example.invalid","pace":{"primary":{"stage":"ahead","expectedUsedPercent":10,"deltaPercent":20,"willLastToReset":false,"summary":"PRIVATE@example.invalid"}},"usage":{"updatedAt":"2030-03-17T17:46:40Z","primary":{"usedPercent":30,"windowMinutes":300},"details":[{"title":"Total usage","rows":[{"label":"Kimi Code","value":"PRIVATE","progress":{"used":0.2,"total":1}},{"label":"Other features","progress":{"used":0.1,"total":1}},{"label":"PRIVATE","value":"PRIVATE"}],"bars":{"PRIVATE":"PRIVATE"}}]}}]);
        let parsed=parse_codexbar(&serde_json::to_vec(&raw).unwrap(),"kimi",1900000000).unwrap();
        let pace=parsed.windows[0].pace.as_ref().unwrap();assert_eq!(pace.stage,PaceStage::Ahead);assert_eq!(pace.delta_percent,20.);assert!(!pace.will_last_to_reset);
        assert_eq!(parsed.metrics.len(),2);assert_eq!(parsed.metrics[0].kind,MetricKind::KimiCodePercent);assert_eq!(parsed.metrics[0].value,20.);
        let text=serde_json::to_string(&parsed).unwrap();for secret in ["PRIVATE","@","summary","bars","details","identity","accountID"] {assert!(!text.contains(secret));}
        for (key,bad) in [("expectedUsedPercent",json!(101)),("deltaPercent",json!(-101)),("stage",json!("PRIVATE")),("deltaPercent",json!(19))] {
            let mut invalid=raw.clone();invalid[0]["pace"]["primary"][key]=bad;let p=parse_codexbar(&serde_json::to_vec(&invalid).unwrap(),"kimi",1900000000).unwrap();assert_eq!(p.windows.len(),1);assert!(p.windows[0].pace.is_none());
        }
        let mut many=raw.clone();many[0]["usage"]["details"][0]["rows"]=json!(vec![json!({"label":"Kimi Code","progress":{"used":0.2,"total":1}});100]);
        assert_eq!(parse_codexbar(&serde_json::to_vec(&many).unwrap(),"kimi",1900000000).unwrap().metrics.len(),8);
        let mut invalid=raw.clone();invalid[0]["usage"]["details"][0]["rows"]=json!([{"label":"Kimi Code","progress":{"used":-1,"total":1}},{"label":"Other features","progress":{"used":2,"total":1}}]);assert!(parse_codexbar(&serde_json::to_vec(&invalid).unwrap(),"kimi",1900000000).unwrap().metrics.is_empty());
        let money=json!([{"provider":"deepseek","usage":{"updatedAt":"2030-03-17T17:46:40Z","primary":{"usedPercent":0,"resetDescription":"¥23.45 (Paid: ¥20.00 / Granted: ¥3.45)"},"details":[{"title":"Usage","rows":[{"label":"Requests","value":"9876"},{"label":"API keys","value":"17"},{"label":"Top model","value":"PRIVATE@example.invalid"}]}]}}]);
        let mut p=parse_codexbar(&serde_json::to_vec(&money).unwrap(),"deepseek",1900000000).unwrap();assert_eq!(p.balances[0].paid_text.as_deref(),Some("¥20.00"));assert_eq!(p.balances[0].granted_text.as_deref(),Some("¥3.45"));assert!(p.windows.is_empty());assert_eq!(p.metrics.len(),1);assert_eq!(p.metrics[0].value,9876.);
        let old=p.clone();p.failure(Error::Timeout);assert!(p.stale);assert_eq!(p.balances,old.balances);assert_eq!(p.metrics,old.metrics);assert_eq!(p.fetched_at,old.fetched_at);
        for suffix in ["¥23.45 (Paid: ¥20.00 / Granted: ¥3.45 PRIVATE)","¥23.45 (Paid: ¥20.00 PRIVATE / Granted: ¥3.45)","¥23.45 (Paid: ¥-1 / Granted: ¥24.45)","¥23.45 (PRIVATE) (Paid: ¥20.00 / Granted: ¥3.45)"] {
            let mut raw=money.clone();raw[0]["usage"]["primary"]["resetDescription"]=json!(suffix);let p=parse_codexbar(&serde_json::to_vec(&raw).unwrap(),"deepseek",1900000000).unwrap();assert_eq!(p.balances[0].amount_text,"¥23.45");assert!(p.balances[0].paid_text.is_none());assert!(p.balances[0].granted_text.is_none());assert!(!serde_json::to_string(&p).unwrap().contains("PRIVATE"));
        }
        let mut raw=money;raw[0]["usage"]["details"][0]["rows"][0]["value"]=json!("9876@example.invalid");assert!(parse_codexbar(&serde_json::to_vec(&raw).unwrap(),"deepseek",1900000000).unwrap().metrics.is_empty());
        let mut invalid=raw[0].clone();invalid["usage"]["primary"]["resetDescription"]=json!("invalid");invalid["usage"]["details"][0]["rows"][0]["value"]=json!("999");
        let p=parse_codexbar(&serde_json::to_vec(&json!([invalid,raw[0].clone()])).unwrap(),"deepseek",1900000000).unwrap();assert!(p.metrics.is_empty());assert!(p.stale);
    }
    #[test]
    fn codexbar_subprocess_failures_timeout_cancel_and_stale_preserve_success() {
        let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let q=Query{source:"codexbar".into(),provider:"claude".into(),interval:300};
        let code=format!("import os\nassert os.listdir('.')==[]\nprint({:?})",serde_json::to_string(&bar()).unwrap());
        let mut p=rt.block_on(run_command(fixture_cmd(&code),&q,Duration::from_secs(2),||false)).unwrap();
        let before=p.clone();
        for (code,cancel,error) in [("import time; time.sleep(5)",false,Error::Timeout),("import time; time.sleep(5)",true,Error::Cancelled),("import sys;sys.exit(1)",false,Error::Process),("print('x'*65537)",false,Error::Limit),("print('not-json')",false,Error::Schema),("print('[{\"provider\":\"claude\",\"error\":{\"message\":\"PRIVATE-ERROR\"}}]')",false,Error::Process)] {
            let failure=rt.block_on(run_command(fixture_cmd(code),&q,Duration::from_millis(200),||cancel));
            assert_eq!(failure,Err(error));p.failure(error);
            assert!(p.stale);assert_eq!(p.windows,before.windows);assert_eq!(p.fetched_at,before.fetched_at);
            assert!(!serde_json::to_string(&p).unwrap().contains("PRIVATE"));
        }
        p.age(1900001000,300);assert!(p.stale);
        let raw=json!([{"provider":"claude","error":{"message":"PRIVATE"}},bar()[0].clone()]);
        let partial=parse_codexbar(&serde_json::to_vec(&raw).unwrap(),"claude",1900000000).unwrap();
        assert!(partial.stale);assert_eq!(partial.windows.len(),2);
    }
    #[test]
    fn missing_executable_reports_the_selected_source() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let work = super::super::pet::WorkDir::new().unwrap();
        // A nonexistent file in our own empty workspace exercises spawn failure
        // without discovering or executing any installed account CLI.
        for (source, expected) in [("codex_native", Error::MissingCodex), ("openusage", Error::MissingOpenUsage), ("codexbar", Error::MissingCodexBar)] {
            let q = Query { source: source.into(), provider: "codex".into(), interval: 300 };
            let cmd = tokio::process::Command::new(work.0.join("not-installed"));
            assert_eq!(rt.block_on(run_command(cmd, &q, Duration::from_millis(100), || false)), Err(expected));
        }
    }
    #[test]
    fn codexbar_monitor_switch_invalidates_previous_source_and_is_lazy() {
        let calls=Arc::new(AtomicU64::new(0));let c=calls.clone();
        let monitor=Monitor::start_with(move |q,_| {c.fetch_add(1,Ordering::Relaxed);let mut p=parse_codexbar(&serde_json::to_vec(&bar()).unwrap(),"claude",1900000000)?;p.source=q.source.clone();Ok(p)});
        assert_eq!(monitor.current(),json!([]));assert_eq!(calls.load(Ordering::Relaxed),0);
        let mut q=Query{source:"codexbar".into(),provider:"claude".into(),interval:300};
        monitor.set_queries(vec![q.clone()]);until(||monitor.current()[0]["status"]!="waiting");
        assert_eq!(monitor.current()[0]["source"],"codexbar");
        q.source="openusage".into();monitor.set_queries(vec![q.clone()]);assert!(!monitor.current().to_string().contains("codexbar"));
        until(||monitor.current()[0]["status"]!="waiting");q.source="codexbar".into();monitor.set_queries(vec![q]);
        assert!(!monitor.current().to_string().contains("openusage"));monitor.set_queries(vec![]);assert_eq!(monitor.current(),json!([]));
    }
    #[test]
    fn query_boundary_rejects_paths_urls_accounts_and_out_of_range_interval() {
        let base = BTreeMap::from([
            ("source".into(), json!("OpenUsage")),
            ("provider".into(), json!("claude")),
            ("refresh_seconds".into(), json!(300)),
        ]);
        assert!(Query::from_props(&base).is_some());
        let mut bar=base.clone();bar.insert("source".into(),json!("CodexBar"));
        assert_eq!(Query::from_props(&bar).unwrap().source,"codexbar");
        for provider in CODEXBAR_PROVIDERS {bar.insert("provider".into(),json!(provider));assert!(Query::from_props(&bar).is_some());}
        for (key, value) in [
            ("provider", json!("claude@FICTIONAL")),
            ("source", json!("/tmp/evil")),
            ("source", json!("https://example.invalid")),
            ("refresh_seconds", json!(1)),
            ("refresh_seconds", json!(9999)),
        ] {
            let mut p = base.clone();
            p.insert(key.into(), value);
            assert!(Query::from_props(&p).is_none());
        }
    }
}
