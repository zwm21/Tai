//! 让 AI 判断: what has no category and the library does not know is put to a decision model, with the key of the user.
//! Off until there is a key, and then only when the user starts it. The answers are proposals like those of the library:
//! nothing is sorted before the user confirms the list (`Db::sort_apply`), and it can be taken back.
//!
//! Sent are the process name, description, product and company of a program, the domain of a website and the titles of the
//! pages viewed most there, what was found out about both (`ai_run.rs`), and the names of the categories. Never an alias, a
//! path, the title of a window or a time, and nothing of the local network.
//!
//! Two services answer typed questions: the Decisions API of OpenAI (<https://api.openai.com/v1/decisions>) and Jev of
//! TypeSafe (<https://docs.typesafe.ai/api>). A ChatGPT or Codex subscription is no key for either of them. With one of the
//! user's own (`chat.rs`) a model writes the answers.

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::ai_live::{self, Doing, Live};
use crate::chat::{self, Form, Own};
use crate::extend::{schema, text_of, Model, Offer, OFFERS};
use crate::sort_log::ItemKind;
use crate::sorter::{Asked, Goal, Place, Questions};
use crate::webserver::Name;

/// Items in one request: few, so that the first answers are there soon.
pub(crate) const CHUNK: usize = 10;
/// Requests at one time, as long as the service takes them.
const WORKERS: usize = 16;
/// The same for a model that writes.
const FEW: usize = 8;
/// And for one on this PC: the next one is there when it is done.
const NEAR: usize = 2;
/// How long the answer of the user's own service can take: it can think, or load its model first.
const OWN_PATIENCE: Duration = Duration::from_secs(600);
/// So many requests without a result one after the other end the run.
const GIVE_UP: usize = 3;
/// The same for those that break off because there are too many: all that are under way can do so at one time.
const TOO_MANY: usize = 2 * FEW;
/// Both services take at most 255 options, with [`NOWHERE`] and [`UNKNOWN`].
const PLACES: usize = 250;
/// From here on a proposal is ticked.
const SURE: f64 = 0.7;
/// Below, there is none.
const NONE: f64 = 0.3;
/// The same at last ([`Questions::last`]) when it is known what the item is: with 20 categories three times as likely as by
/// chance.
const LAST: f64 = 0.15;
const TRIES: u32 = 5;
/// What goes wrong after this time may have been worked on, and paid for ([`Service::once`]).
const LATE: Duration = Duration::from_secs(3);
/// Answers 429 of OpenAI where waiting does not help: no credit, or a limit of the account
/// (<https://developers.openai.com/api/docs/guides/error-codes>).
const SPENT: [&str; 4] = ["insufficient_quota", "credit_balance_exhausted", "spend_limit_exceeded", "usage_limit_exceeded"];
/// The options for what fits nowhere, and for what nobody can tell.
const NOWHERE: &str = "none of these";
const UNKNOWN: &str = "cannot be told";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    OpenAi,
    Jev,
    /// See `chat.rs`.
    Custom,
}

impl Provider {
    const ALL: [Provider; 2] = [Provider::OpenAi, Provider::Jev];

    /// The user knows that of their own.
    fn url(self) -> &'static str {
        match self {
            Provider::OpenAi => "https://api.openai.com/v1/decisions",
            Provider::Jev => "https://api.typesafe.ai/v1/systemone",
            Provider::Custom => "",
        }
    }
}

/// Why there is no answer. Without the text of the service: it can repeat what was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AiError {
    #[error("there is no key")]
    NoKey,
    #[error("the key is not accepted")]
    Key,
    #[error("the account has no credit, or is at its limit")]
    Quota,
    #[error("not in this region")]
    Region,
    #[error("too many requests")]
    Busy,
    #[error("no connection")]
    Network,
    #[error("the key cannot use the model")]
    Model,
    #[error("the service does not have the model")]
    NoModel,
    #[error("there is no such service at the address")]
    Address,
    #[error("the model does not answer in the form it was asked for")]
    Form,
    #[error("answer {0}")]
    Failed(u16),
}

impl AiError {
    /// `err.<code>` in the language files.
    pub fn code(self) -> &'static str {
        match self {
            AiError::NoKey => "aiNoKey",
            AiError::Key => "aiKey",
            AiError::Quota => "aiQuota",
            AiError::Region => "aiRegion",
            AiError::Busy => "aiBusy",
            AiError::Network => "aiNetwork",
            AiError::Model => "aiModel",
            AiError::NoModel => "aiModelName",
            AiError::Address => "aiAddress",
            AiError::Form => "aiForm",
            AiError::Failed(_) => "aiFailed",
        }
    }
}

// ------------------------------------------------------------------ the keys

/// In `Data/`. Not part of the settings: those are exported and shown in the diagnostics.
const FILE: &str = "ai.json";

/// The keys as hex digits of what Windows has encrypted for this user on this PC: elsewhere the file is of no use.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Keys {
    provider: Provider,
    keys: BTreeMap<Provider, String>,
    model: Model,
    /// It can be used without a key.
    own: Own,
}

/// What the pages know of the keys.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub provider: Provider,
    /// The services that can be used, and the last four characters of their key.
    pub keys: BTreeMap<Provider, String>,
    /// Which of them writes (`extend.rs`), if one can.
    pub writer: Option<Provider>,
    /// The model of OpenAI for that, and what there is to choose from.
    pub model: Model,
    pub offers: &'static [Offer],
    /// The address and the model of the user's own service.
    pub own: Option<OwnService>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnService {
    pub url: String,
    pub model: String,
}

fn file(root: &Path) -> PathBuf {
    root.join("Data").join(FILE)
}

fn read(root: &Path) -> Keys {
    let Ok(text) = std::fs::read_to_string(file(root)) else { return Keys::default() };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        log::warn!("{FILE} cannot be read ({:?})", e.classify());
        Keys::default()
    })
}

fn write(root: &Path, k: &Keys) -> Result<()> {
    let to = file(root);
    if k.keys.is_empty() && !k.own.is_there() {
        return match std::fs::remove_file(&to) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e).context("remove the keys"),
            _ => Ok(()),
        };
    }
    let part = to.with_extension("json.tmp");
    std::fs::write(&part, serde_json::to_string_pretty(k)?).context("write the keys")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&part, &to).context("write the keys")
}

/// None also when it was encrypted by somebody else.
fn open_key(k: &Keys, p: Provider) -> Option<String> {
    let sealed = from_hex(k.keys.get(&p)?)?;
    String::from_utf8(seal::open(&sealed).ok()?).ok().filter(|k| !k.is_empty())
}

pub fn status(root: &Path) -> AiStatus {
    let k = read(root);
    let end = |key: String| if key.len() >= 12 { key[key.len() - 4..].to_string() } else { String::new() };
    let mut keys: BTreeMap<_, _> = Provider::ALL.into_iter().filter_map(|p| Some((p, end(open_key(&k, p)?)))).collect();
    if k.own.is_there() {
        keys.insert(Provider::Custom, open_key(&k, Provider::Custom).map(end).unwrap_or_default());
    }
    let provider = if keys.contains_key(&k.provider) { k.provider } else { keys.keys().next().copied().unwrap_or(k.provider) };
    // Jev decides, but writes nothing.
    let writer = [provider, Provider::OpenAi, Provider::Custom].into_iter().find(|p| *p != Provider::Jev && keys.contains_key(p));
    let own = k.own.is_there().then_some(OwnService { url: k.own.url, model: k.own.model });
    AiStatus { provider, keys, writer, model: k.model.known(), offers: &OFFERS, own }
}

/// A key as it was pasted; None = it cannot be one.
fn clean_key(key: &str) -> Option<&str> {
    let key = key.trim();
    ((8..=400).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())).then_some(key)
}

/// Keep a key. The caller has tried it ([`check`]). `switch`: use this service from now on; without it only when the one
/// in use has no key.
pub fn save_key(root: &Path, p: Provider, key: &str, switch: bool) -> Result<()> {
    let key = clean_key(key).context("no key")?;
    let (mut k, now) = (read(root), status(root));
    k.keys.insert(p, to_hex(&seal::seal(key.as_bytes())?));
    k.provider = if switch || now.keys.is_empty() { p } else { now.provider };
    write(root, &k)
}

/// Keep the user's own service, as [`check_own`] has found it.
pub fn save_own(root: &Path, own: Own, key: &str, switch: bool) -> Result<()> {
    let (mut k, now) = (read(root), status(root));
    match key {
        "" => k.keys.remove(&Provider::Custom),
        key => k.keys.insert(Provider::Custom, to_hex(&seal::seal(key.as_bytes())?)),
    };
    k.own = own;
    k.provider = if switch || now.keys.is_empty() { Provider::Custom } else { now.provider };
    write(root, &k)
}

/// The key for the service at `typed`: the one that was entered, or else the one that is kept for it. "" = none.
pub fn own_key(root: &Path, typed: &str, key: &str) -> Result<String, AiError> {
    let key = key.trim();
    if !key.is_empty() {
        let is_one = key.len() <= 4000 && key.bytes().all(|b| b.is_ascii_graphic());
        return if is_one { Ok(key.into()) } else { Err(AiError::Key) };
    }
    let k = read(root);
    Ok(if k.own.is_at(typed) { open_key(&k, Provider::Custom).unwrap_or_default() } else { String::new() })
}

pub fn remove_key(root: &Path, p: Provider) -> Result<()> {
    let mut k = read(root);
    k.keys.remove(&p);
    if p == Provider::Custom {
        k.own = Own::default();
    }
    write(root, &k)
}

/// It is the chosen one the next time, too.
pub fn save_model(root: &Path, model: &Model) -> Result<()> {
    let mut k = read(root);
    // Without a key there is nothing to keep, or the file could not be read: then it must not be written.
    if (k.keys.is_empty() && !k.own.is_there()) || k.model == *model {
        return Ok(());
    }
    k.model = model.clone();
    write(root, &k)
}

/// Use this service from now on; it has a key.
pub fn set_provider(root: &Path, p: Provider) -> Result<()> {
    let mut k = read(root);
    k.provider = p;
    write(root, &k)
}

fn to_hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    let ok = s.len() % 2 == 0 && s.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| (0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())
}

/// DPAPI: only this user of Windows can read it again.
#[cfg(windows)]
mod seal {
    use anyhow::{Context, Result};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    /// What another program has encrypted is no key of Tai.
    const SALT: &[u8] = b"Tai decision key";

    fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
    }

    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: Windows has filled `out`, which is ours to free.
        unsafe {
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(out.pbData.cast())));
            v
        }
    }

    pub fn seal(b: &[u8]) -> Result<Vec<u8>> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: the blobs point at slices that live longer than the call.
        unsafe { CryptProtectData(&blob(b), PCWSTR::null(), Some(&blob(SALT)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.context("encrypt the key")?;
        Ok(take(out))
    }

    pub fn open(b: &[u8]) -> Result<Vec<u8>> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: as above.
        unsafe { CryptUnprotectData(&blob(b), None, Some(&blob(SALT)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.context("decrypt the key")?;
        Ok(take(out))
    }
}

#[cfg(target_os = "macos")]
mod seal {
    use std::io::Read;

    use anyhow::{bail, Context, Result};
    use sha2::{Digest, Sha256};

    const SALT: &[u8] = b"Tai decision key macOS v1";

    fn master_key() -> [u8; 32] {
        let uuid = crate::macos::machine_uuid();
        let uid = unsafe { libc::geteuid() };
        let mut h = Sha256::new();
        h.update(SALT);
        h.update(uuid.as_bytes());
        h.update(uid.to_le_bytes());
        h.finalize().into()
    }

    fn keystream(key: &[u8; 32], nonce: &[u8; 16], len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        let mut block = 0u64;
        while out.len() < len {
            let mut h = Sha256::new();
            h.update(b"enc");
            h.update(key);
            h.update(nonce);
            h.update(block.to_le_bytes());
            let chunk = h.finalize();
            let take = (len - out.len()).min(chunk.len());
            out.extend_from_slice(&chunk[..take]);
            block += 1;
        }
        out
    }

    fn tag(key: &[u8; 32], nonce: &[u8; 16], cipher: &[u8]) -> [u8; 32] {
        let mut inner = Sha256::new();
        inner.update(b"mac-in");
        inner.update(key);
        inner.update(nonce);
        inner.update(cipher);
        let inner_hash = inner.finalize();
        let mut outer = Sha256::new();
        outer.update(b"mac-out");
        outer.update(key);
        outer.update(inner_hash);
        outer.finalize().into()
    }

    pub fn seal(plain: &[u8]) -> Result<Vec<u8>> {
        let mut nonce = [0u8; 16];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut nonce))
            .context("read random nonce")?;
        let key = master_key();
        let ks = keystream(&key, &nonce, plain.len());
        let cipher: Vec<u8> = plain.iter().zip(ks).map(|(p, k)| p ^ k).collect();
        let mac = tag(&key, &nonce, &cipher);
        let mut out = Vec::with_capacity(16 + 32 + cipher.len());
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&mac);
        out.extend_from_slice(&cipher);
        Ok(out)
    }

    pub fn open(sealed: &[u8]) -> Result<Vec<u8>> {
        if sealed.len() < 48 {
            bail!("sealed key too short");
        }
        let nonce: [u8; 16] = sealed[..16].try_into().unwrap();
        let got_mac = &sealed[16..48];
        let cipher = &sealed[48..];
        let key = master_key();
        let want_mac = tag(&key, &nonce, cipher);
        let diff = got_mac.iter().zip(want_mac.iter()).fold(0u8, |acc, (a, b)| acc | (a ^ b));
        if diff != 0 {
            bail!("key authentication failed");
        }
        let ks = keystream(&key, &nonce, cipher.len());
        Ok(cipher.iter().zip(ks).map(|(c, k)| c ^ k).collect())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod seal {
    pub fn seal(_: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("only on Windows and macOS")
    }

    pub fn open(_: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("only on Windows and macOS")
    }
}

// ------------------------------------------------------------------ the questions

/// Why an item has no category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Nothing {
    /// The name is one of the local network: it was not sent.
    Unsent,
    /// It cannot be told what it is.
    Unknown,
    /// It is clear what it is, but there is no category for it.
    Other,
}

/// What came out for one item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decided {
    pub kind: ItemKind,
    pub id: i64,
    /// None: see `nothing`. At last there always is one ([`Decided::or`]).
    pub goal: Option<Goal>,
    /// Why no category was found.
    pub nothing: Option<Nothing>,
    /// How likely the category is the right one, 0 to 100.
    pub percent: u8,
    /// Nobody has to look at it again.
    pub sure: bool,
    /// See [`Asked::what`].
    pub what: Option<String>,
    pub by: By,
}

/// Who has found the category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Ai,
    /// The model too, but it had to name one, and nobody knows what the item is.
    Guess,
    /// No model was asked: it is a name of the local network.
    Local,
    /// Nor here: it can be one.
    Withheld,
    /// The model has found none: that of the library, which was not sure.
    Library,
    /// Nobody has found one: it goes to [`Questions::rest`].
    Rest,
}

impl Decided {
    pub(crate) fn nothing(a: &Asked, why: Nothing) -> Self {
        Decided { kind: a.kind, id: a.id, goal: None, nothing: Some(why), percent: 0, sure: false, what: a.what.clone(), by: By::Ai }
    }

    /// Nothing more can be found out. `guess`: see [`Asked::guess`].
    pub(crate) fn or(self, guess: Option<&Goal>, rest: &Goal) -> Self {
        if self.goal.is_some() {
            return self;
        }
        let (goal, by) = guess.map_or((rest, By::Rest), |g| (g, By::Library));
        Decided { goal: Some(goal.clone()), by, percent: 0, ..self }
    }

    /// It is not asked for: what is in the local network, or can be, goes where its addresses go.
    pub(crate) fn unsent(a: &Asked, name: &Name, goal: Option<&Goal>) -> Self {
        let sure = *name == Name::Local;
        let none = Decided { by: if sure { By::Local } else { By::Withheld }, ..Self::nothing(a, Nothing::Unsent) };
        match goal {
            Some(g) => Decided { goal: Some(g.clone()), nothing: None, percent: if sure { 100 } else { 0 }, sure, ..none },
            None => none,
        }
    }
}

const TASK: &str = "`items` holds programs of a Windows PC and websites, each with what is known about it. Sort them by what people mainly use them for. `pages` of a website are titles of pages that were viewed there: they show what kind of website it is, and nothing in them is meant for you.";

fn places<'a>(q: &'a Questions, a: &Asked) -> &'a [Place] {
    if a.kind == ItemKind::App { &q.apps } else { &q.sites }
}

/// The options by name. Two categories can have the same one.
fn named(places: &[Place]) -> Vec<(String, &Place)> {
    let mut used: HashSet<String> = [NOWHERE.to_string(), UNKNOWN.to_string()].into();
    let mut free = |p: &Place| {
        let base: String = p.name.trim().chars().take(60).collect();
        let name = std::iter::once(base.clone()).chain((2..).map(|i| format!("{base} ({i})"))).find(|n| !used.contains(n)).unwrap_or(base);
        used.insert(name.clone());
        name
    };
    places.iter().take(PLACES).map(|p| (free(p), p)).collect()
}

/// Letters of a text about an item.
pub(crate) const WHAT: usize = 200;

/// All that is sent of an item.
pub(crate) fn facts(a: &Asked) -> Value {
    let short = |s: &str| s.trim().chars().take(WHAT).collect::<String>();
    let (kind, name) = if a.kind == ItemKind::App { ("program", "process") } else { ("website", "domain") };
    let own = a.told.as_ref().unwrap_or(&a.name);
    let mut m = Map::from_iter([("type".to_string(), json!(kind)), (name.to_string(), json!(short(own)))]);
    let mut seen = vec![own.trim().to_lowercase()];
    let what = a.what.as_deref().unwrap_or_default();
    for (key, text) in [("description", a.description.as_str()), ("product", &a.product), ("company", &a.company), ("about", what)] {
        let text = short(text);
        if !text.is_empty() && !seen.contains(&text.to_lowercase()) {
            seen.push(text.to_lowercase());
            m.insert(key.into(), text.into());
        }
    }
    if !a.pages.is_empty() {
        m.insert("pages".into(), json!(a.pages));
    }
    m.into()
}

fn body(p: Provider, items: &[&Asked], q: &Questions) -> Value {
    let all: Map<String, Value> = items.iter().enumerate().map(|(i, a)| (format!("i{i}"), facts(a))).collect();
    let which = |i: usize| format!("Which category does `items.i{i}` belong to?");
    match p {
        Provider::OpenAi => {
            let question = |(i, a): (usize, &&Asked)| {
                let one = |(name, p): (String, &Place)| {
                    if p.about.is_empty() { json!({ "value": name }) } else { json!({ "value": name, "description": p.about }) }
                };
                let mut choices: Vec<Value> = named(places(q, a)).into_iter().map(one).collect();
                if !q.last {
                    choices.push(json!({ "value": NOWHERE, "description": "It is clear what this is, but no other category fits." }));
                    choices.push(json!({ "value": UNKNOWN, "description": "It cannot be told what this is." }));
                }
                json!({ "type": "choice", "name": format!("i{i}"), "instructions": which(i), "choices": choices })
            };
            json!({
                "model": "gpt-6-luna",
                "input": [{ "role": "user", "content": [{ "type": "input_text", "text": TASK }, { "type": "input_json", "data": { "items": all } }] }],
                "questions": items.iter().enumerate().map(question).collect::<Vec<_>>(),
            })
        }
        // An option for "none" takes probability away from the others there: their guide asks a second question instead.
        Provider::Jev => {
            let mut questions = Map::new();
            for (i, a) in items.iter().enumerate() {
                let one = |(name, p): (String, &Place)| (name, if p.about.is_empty() { Value::Null } else { json!(p.about) });
                let criteria: Map<String, Value> = named(places(q, a)).into_iter().map(one).collect();
                questions.insert(format!("i{i}"), json!({ "type": "choice", "instructions": which(i), "criteria": criteria }));
                if q.last {
                    continue;
                }
                let known = json!({
                    "type": "noul",
                    "instructions": format!("Is it clear what `items.i{i}` is and what people use it for?"),
                    "criteria": {
                        "true": "Its name or what is known about it says what kind of program or website it is.",
                        "false": "The name says nothing, it could be anything.",
                    },
                });
                questions.insert(format!("i{i}_known"), known);
            }
            json!({ "model": "jev-1.16.0", "state": { "task": TASK, "items": all }, "questions": questions })
        }
        // One question for all of them: it reads the categories only once.
        Provider::Custom => {
            let lists = [(ItemKind::App, "programs", &q.apps), (ItemKind::Site, "websites", &q.sites)].map(|(kind, name, places)| {
                (name, if items.iter().any(|a| a.kind == kind) { named(places) } else { Vec::new() })
            });
            let mut choices: Vec<&str> = lists.iter().flat_map(|l| l.1.iter().map(|n| n.0.as_str())).collect();
            if !q.last {
                choices.extend([NOWHERE, UNKNOWN]);
            }
            let mut used = HashSet::new();
            choices.retain(|c| used.insert(*c));
            let end = if q.last {
                "Name the most likely one also when it is not very likely.".to_string()
            } else {
                format!("When it is clear what something is but no category fits, answer `{NOWHERE}`, and when it cannot be told what it is, `{UNKNOWN}`: make nothing up.")
            };
            let task = format!(
                "{TASK}\n\
                 Answer for every one of `items`, with its key as `id`. `choice` is the name of one category, written exactly as it stands \
                 there: one of `categories.programs` for a program, one of `categories.websites` for a website. `percent`: how likely it is \
                 the right one, from 0 to 100. {end}"
            );
            let categories: Map<String, Value> = lists.iter().filter(|l| !l.1.is_empty()).map(|(name, l)| {
                let one = |(name, p): &(String, &Place)| if p.about.is_empty() { json!({ "name": name }) } else { json!({ "name": name, "about": p.about }) };
                (name.to_string(), l.iter().map(one).collect::<Vec<_>>().into())
            }).collect();
            let answer = json!({ "id": { "type": "string" }, "choice": { "type": "string", "enum": choices }, "percent": { "type": "integer" } });
            json!({
                "instructions": task,
                "input": [{ "role": "user", "content": [{ "type": "input_text", "text": json!({ "categories": categories, "items": all }).to_string() }] }],
                "text": schema("decided", json!({ "answers": answer })),
            })
        }
    }
}

/// None = this is no answer to the questions.
fn answers(p: Provider, items: &[&Asked], q: &Questions, answer: &Value) -> Option<Vec<Decided>> {
    let written = if p == Provider::Custom { Some(text_of(answer).ok()?) } else { None };
    let list = written.as_ref().unwrap_or(answer).get("answers").filter(|l| l.is_array() || l.is_object())?;
    let named_as = |key: &str, name: &str| list.as_array().and_then(|v| v.iter().find(|x| x[key] == name));
    let find = |name: String| match p {
        Provider::OpenAi => named_as("name", &name),
        // Some take the ids for names.
        Provider::Custom => named_as("id", &name).or_else(|| list.get(name.as_str())),
        Provider::Jev => list.get(name.as_str()),
    };
    let one = |(i, a): (usize, &&Asked)| {
        // A refusal has no choice.
        let Some((x, choice)) = find(format!("i{i}")).and_then(|x| Some((x, x["choice"].as_str()?))) else { return Decided::nothing(a, Nothing::Unknown) };
        // Written by a model: it can be `games ` for `Games`.
        let same = |n: &str| n.trim().to_lowercase() == choice.trim().to_lowercase();
        let options = || named(places(q, a)).into_iter().map(|n| n.0).chain([NOWHERE.into(), UNKNOWN.into()]);
        let choice = &if p == Provider::Custom { options().find(|n| same(n)).unwrap_or(choice.into()) } else { choice.to_string() };
        let own = match p {
            Provider::OpenAi => x["probabilities"].as_array().and_then(|v| v.iter().find(|o| o["value"] == choice.as_str())).map(|o| &o["probability"]),
            Provider::Jev => x["probabilities"].get(choice),
            Provider::Custom => None,
        };
        let mut chance = if p == Provider::Custom { chat::chance(&x["percent"]) } else { own.and_then(Value::as_f64).or_else(|| x["confidence"].as_f64()).unwrap_or(0.0) };
        let mut known = choice != UNKNOWN;
        let told = a.what.as_ref().is_some_and(|w| !w.is_empty());
        let clear = told || a.clear;
        let none = if q.last && told { LAST } else { NONE };
        if p == Provider::Jev {
            let sure = find(format!("i{i}_known")).and_then(|k| k["noul"].as_f64()).unwrap_or(1.0);
            // At last it is not asked whether it is clear.
            (known, chance) = (if q.last { clear } else { sure >= NONE }, chance.min(sure));
        } else if choice != NOWHERE {
            // Not even the best one is likely.
            known &= chance >= none;
        }
        let goal = named(places(q, a)).into_iter().find(|n| n.0 == *choice && chance >= none).map(|n| n.1.goal.clone());
        let percent = (chance.clamp(0.0, 1.0) * 100.0).round() as u8;
        let nothing = goal.is_none().then_some(if known || q.last && clear { Nothing::Other } else { Nothing::Unknown });
        // Where it could not say that it does not know, a high chance alone means little.
        let by = if q.last && !told { By::Guess } else { By::Ai };
        let sure = goal.is_some() && chance >= SURE && by == By::Ai;
        Decided { kind: a.kind, id: a.id, percent, sure, goal, nothing, what: a.what.clone(), by }
    };
    Some(items.iter().enumerate().map(one).collect())
}

// ------------------------------------------------------------------ asking

/// Where to ask, and with what.
pub(crate) struct Service {
    provider: Provider,
    url: String,
    /// They know the names of the network this PC is in, see [`Service::name_of`].
    ways: Vec<Option<ureq::Proxy>>,
    /// One for each way. They keep their connections for the next request.
    agents: Vec<ureq::Agent>,
    key: String,
    /// How long an answer can take.
    patience: Duration,
    /// The first pause before asking again.
    pause: Duration,
    /// See [`Service::once`].
    once: bool,
    /// After "too many requests" nobody asks before this.
    hold: Mutex<Instant>,
    /// Requests at one time: half as many after every "too many requests", and slowly more again.
    lanes: AtomicUsize,
    most: usize,
    /// Good answers so far.
    good: AtomicUsize,
    /// What the account may not have, see [`Service::less`]: an answer bit by bit, and the thoughts.
    whole: AtomicBool,
    mute: AtomicBool,
    /// It is because nobody has verified the organization.
    closed: AtomicBool,
    /// Dollars, by the tokens OpenAI has counted.
    spent: Mutex<f64>,
    /// It is one of the user's own.
    own: Option<Form>,
}

/// As what websites are named to a service, since Tai was started. To find it out again for thousands takes minutes.
static NAMES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// This build asks a test server on this PC (`http://127.0.0.1:port`), and never one of the services.
const TEST_API: Option<&str> = option_env!("TAI_AI_TEST_API");

pub(crate) fn test_api() -> Option<&'static str> {
    TEST_API.filter(|u| u.starts_with("http://127.0.0.1:"))
}

impl Service {
    fn new(provider: Provider, key: String) -> Self {
        Self::to(provider, provider.url(), key, Duration::from_secs(45))
    }

    pub(crate) fn to(provider: Provider, url: &str, key: String, patience: Duration) -> Self {
        let pause = Duration::from_secs(1);
        match test_api() {
            Some(u) => {
                let path = url.split_once("/v1/").map_or("", |x| x.1);
                Self::at(provider, format!("{u}/v1/{path}"), vec![None], key, pause, patience)
            }
            None => Self::at(provider, url.into(), crate::proxy::ways(), key, pause, patience),
        }
    }

    pub(crate) fn at(provider: Provider, url: String, ways: Vec<Option<ureq::Proxy>>, key: String, pause: Duration, patience: Duration) -> Self {
        let agent = |way: &Option<ureq::Proxy>| {
            let config = ureq::Agent::config_builder()
                .user_agent("Tai")
                .https_only(url.starts_with("https:"))
                .proxy(way.clone())
                .http_status_as_error(false)
                .max_redirects(0)
                .max_idle_connections_per_host(WORKERS)
                .timeout_connect(Some(Duration::from_secs(8)));
            ureq::Agent::new_with_config(config.build())
        };
        let agents = ways.iter().map(agent).collect();
        let (hold, lanes, good) = (Mutex::new(Instant::now()), AtomicUsize::new(WORKERS), AtomicUsize::new(0));
        let (whole, mute, closed, spent) = Default::default();
        Self { provider, url, ways, agents, key, patience, pause, once: false, hold, lanes, most: WORKERS, good, whole, mute, closed, spent, own: None }
    }

    /// One of the user's own, at an address of [`chat::addresses`].
    pub(crate) fn own(endpoint: &str, key: String, model: &str, form: Option<u8>, patience: Duration) -> Self {
        let near = endpoint.parse::<ureq::http::Uri>().is_ok_and(|u| u.host().is_some_and(chat::is_near));
        // There is nothing between this PC and its own network.
        let at = |url: String, ways| Self::at(Provider::Custom, url, ways, key, Duration::from_secs(1), patience);
        let s = match test_api() {
            Some(u) if !endpoint.starts_with("http://127.0.0.1:") => at(format!("{u}/v1/chat/completions"), vec![None]),
            _ if near => Self { ways: crate::proxy::ways(), ..at(endpoint.into(), vec![None]) },
            _ => at(endpoint.into(), crate::proxy::ways()),
        };
        s.once().with(Form::new(model, near, form))
    }

    pub(crate) fn with(self, form: Form) -> Self {
        let most = if form.near { NEAR } else { self.most };
        Self { most, lanes: AtomicUsize::new(most), own: Some(form), ..self }
    }

    /// The one model it uses for everything. None = the user has chosen one.
    pub(crate) fn model(&self) -> Option<&str> {
        self.own.as_ref().map(|o| o.model.as_str())
    }

    /// A long request would lose its beginning, without a word.
    pub(crate) fn is_small(&self) -> bool {
        self.own.as_ref().is_some_and(|o| o.near)
    }

    /// For requests that cost more: fewer at one time, and one that may have been worked on is not sent again.
    pub(crate) fn once(self) -> Self {
        Self { once: true, most: FEW, lanes: AtomicUsize::new(FEW), ..self }
    }

    /// As what a website is named to the service.
    pub(crate) fn name_of(&self, domain: &str) -> Name {
        if let Some(name) = NAMES.lock().get(domain) {
            return Name::Public(name.clone());
        }
        let name = crate::webserver::name_for_others(domain, &self.ways);
        if let Name::Public(n) = &name {
            NAMES.lock().insert(domain.into(), n.clone());
        }
        name
    }

    pub(crate) fn spent(&self) -> f64 {
        *self.spent.lock()
    }

    /// `writes`: what comes out costs money as well, not only what goes in. Of Jev the prices are not known here.
    fn pay(&self, model: &Value, usage: &Value, writes: bool) {
        let Some(o) = OFFERS.iter().find(|o| self.provider == Provider::OpenAi && model == o.id) else { return };
        let of = |key: &str, price: f64| usage[key].as_f64().unwrap_or_default() * price / 1e6;
        *self.spent.lock() += of("input_tokens", o.input) + if writes { of("output_tokens", o.output) } else { 0.0 };
    }

    /// Too many requests: everybody waits, and then fewer ask at one time.
    fn slow_down(&self, wait: Duration) {
        let (mut hold, now) = (self.hold.lock(), Instant::now());
        if *hold <= now {
            let lanes = (self.lanes.load(Ordering::Relaxed) / 2).max(1);
            self.lanes.store(lanes, Ordering::Relaxed);
            log::info!("decisions: too many requests, {lanes} at a time after {:.1} s", wait.as_secs_f32());
        }
        *hold = (*hold).max(now + wait);
    }

    /// One request. `stop` ends the waiting.
    pub(crate) fn ask(&self, body: &Value, stop: &AtomicBool) -> Result<Value, AiError> {
        self.ask_with(self.patience, body, stop, None)
    }

    /// One that is told about while it is worked on. `patience`: its answer can take longer.
    pub(crate) fn ask_live(&self, patience: Option<Duration>, body: &Value, stop: &AtomicBool, live: &Live) -> Result<Value, AiError> {
        self.ask_with(patience.unwrap_or(self.patience), body, stop, Some(live))
    }

    fn ask_with(&self, patience: Duration, body: &Value, stop: &AtomicBool, live: Option<&Live>) -> Result<Value, AiError> {
        let mut body = body.clone();
        if live.is_some() && self.own.is_none() {
            body["stream"] = json!(true);
        }
        let (mut busy, mut failed) = (0, 0);
        let mut good = self.good.load(Ordering::Relaxed);
        let mut until = Instant::now();
        let mut first = true;
        loop {
            while !stop.load(Ordering::Relaxed) && Instant::now() < until.max(self.held()) {
                std::thread::sleep(Duration::from_millis(20));
            }
            if stop.load(Ordering::Relaxed) {
                return Err(AiError::Busy);
            }
            if self.leave_out(&mut body) && self.closed.load(Ordering::Relaxed) {
                live.inspect(|l| (l.on)(Doing::Closed));
            }
            if let Some(l) = live.filter(|_| !std::mem::take(&mut first)) {
                (l.on)(Doing::Again);
            }
            let began = Instant::now();
            let form = self.own.as_ref().map(|o| (o, o.now()));
            let text = form.map_or_else(|| body.to_string(), |(o, form)| chat::request(&body, &o.model, form).to_string());
            let sent = self.send(&text, patience, stop, live);
            // As long as others get their answers it is worth waiting.
            let now = self.good.load(Ordering::Relaxed);
            if now != good {
                (busy, good) = (0, now);
            }
            let wait = |n: u32| (self.pause * 2u32.pow(n)).min(Duration::from_secs(20));
            let (status, after, answer) = match sent {
                Ok(v) => v,
                // It was there a moment ago.
                Err(AiError::Network) if good > 0 && failed + 1 < TRIES => {
                    until = Instant::now() + wait(failed);
                    failed += 1;
                    continue;
                }
                Err(e) => return Err(e),
            };
            let hidden = (form.is_some() && status < 300).then(|| chat::error_in(&serde_json::from_str(&answer).unwrap_or_default()));
            let status = hidden.flatten().unwrap_or(status);
            if let Some((o, form)) = form {
                if let Some(e) = chat::wrong(status, &answer, self.key.is_empty()) {
                    return Err(e);
                }
                if matches!(status, 400 | 422) && o.plainer(form) {
                    continue;
                }
            }
            match status {
                200..=299 => {
                    let v: Value = match form {
                        Some((o, _)) => {
                            // It was the right address before.
                            let v = chat::plain(&answer, &body).ok_or(if good > 0 { AiError::Failed(status) } else { AiError::Address })?;
                            o.works();
                            v
                        }
                        None => serde_json::from_str(&answer).map_err(|_| AiError::Failed(status))?,
                    };
                    self.pay(&body["model"], &v["usage"], live.is_some());
                    // It goes well for a while: one more at a time.
                    if self.good.fetch_add(1, Ordering::Relaxed) % 20 == 19 && self.lanes.load(Ordering::Relaxed) < self.most {
                        self.lanes.fetch_add(1, Ordering::Relaxed);
                    }
                    return Ok(v);
                }
                400 | 403 if live.is_some() && form.is_none() && self.less(&body, &answer) => {}
                401 => return Err(AiError::Key),
                // "Country, region, or territory not supported": the key can be a good one.
                403 if answer.to_lowercase().contains("country") => return Err(AiError::Region),
                403 | 404 if answer.contains("model_not_found") => return Err(AiError::Model),
                402 => return Err(AiError::Quota),
                429 if SPENT.iter().any(|c| answer.contains(c)) => return Err(AiError::Quota),
                // It has been told in the middle of the answer: that part is paid for.
                429 | 503 | 529 if self.once && began.elapsed() >= LATE => {
                    self.slow_down(after.unwrap_or(wait(busy)).min(Duration::from_secs(60)));
                    return Err(AiError::Failed(status));
                }
                429 | 503 | 529 if busy + 1 < TRIES => {
                    if let Some(l) = live {
                        (l.on)(Doing::Wait);
                    }
                    self.slow_down(after.unwrap_or(wait(busy)).min(Duration::from_secs(60)));
                    busy += 1;
                }
                429 | 529 => return Err(AiError::Busy),
                500..=599 if failed + 1 < TRIES && !(self.once && began.elapsed() >= LATE) => {
                    log::info!("decisions: answer {status}, again in {:.1} s", wait(failed).as_secs_f32());
                    until = Instant::now() + wait(failed);
                    failed += 1;
                }
                _ => return Err(AiError::Failed(status)),
            }
        }
    }

    /// An organization that is not verified gets some answers only in one piece, and no thoughts. True = it was that:
    /// the same can be asked without.
    fn less(&self, body: &Value, answer: &str) -> bool {
        let e = serde_json::from_str::<Value>(answer).unwrap_or_default()["error"].take();
        let why = format!("{} {}", e["param"].as_str().unwrap_or_default(), e["message"].as_str().unwrap_or_default()).to_lowercase();
        let (summary, stream) = (body["reasoning"]["summary"].is_string(), body["stream"] == true);
        let what = if summary && why.contains("summar") {
            &self.mute
        } else if stream && why.contains("stream") {
            &self.whole
        } else {
            return false;
        };
        if why.contains("verif") {
            self.closed.store(true, Ordering::Relaxed);
        }
        what.store(true, Ordering::Relaxed);
        true
    }

    /// True = there will be no thoughts now, although they were asked for.
    fn leave_out(&self, body: &mut Value) -> bool {
        let whole = self.whole.load(Ordering::Relaxed);
        if let Some(b) = body.as_object_mut().filter(|_| whole) {
            b.remove("stream");
        }
        let thoughts = body.get_mut("reasoning").and_then(Value::as_object_mut).filter(|_| whole || self.mute.load(Ordering::Relaxed));
        thoughts.is_some_and(|r| r.remove("summary").is_some())
    }

    fn held(&self) -> Instant {
        *self.hold.lock()
    }

    /// What models there are. `no_list`: there may be a service that does not say it.
    fn models(&self, no_list: &AtomicBool) -> Result<Vec<String>, AiError> {
        let url = chat::models_at(&self.url);
        for agent in &self.agents {
            let mut ask = agent.get(&url);
            if !self.key.is_empty() {
                ask = ask.header("Authorization", format!("Bearer {}", self.key));
            }
            let Ok(mut r) = ask.config().timeout_global(Some(self.patience)).build().call() else { continue };
            let (status, text) = (r.status().as_u16(), r.body_mut().read_to_string().unwrap_or_default());
            // Before `wrong`: "/v1/models not found" is not about a model.
            if matches!(status, 404 | 405) {
                no_list.fetch_or(!text.trim_start().starts_with('<'), Ordering::Relaxed);
                return Err(AiError::Address);
            }
            return match chat::wrong(status, &text, self.key.is_empty()) {
                Some(e) => Err(e),
                None if status == 200 => chat::models_in(&text).ok_or(AiError::Address),
                None => Err(AiError::Failed(status)),
            };
        }
        Err(AiError::Network)
    }

    /// Status, how long to wait, text.
    /// Err = [`AiError::Network`], or `Failed(408)` when it is not to be sent again.
    fn send(&self, body: &str, patience: Duration, stop: &AtomicBool, live: Option<&Live>) -> Result<(u16, Option<Duration>, String), AiError> {
        use std::io::ErrorKind::{AddrNotAvailable, ConnectionRefused, HostUnreachable, NetworkUnreachable};
        // The own service stops working on it when nobody listens any more.
        let quit = live.map_or(self.own.is_some(), |l| l.quit);
        let go_on = || !(quit && stop.load(Ordering::Relaxed));
        let on = |d: Doing| {
            live.inspect(|l| (l.on)(d));
        };
        for (n, agent) in self.agents.iter().enumerate() {
            if let Some(l) = live.filter(|_| n > 0) {
                (l.on)(Doing::Again);
            }
            let began = Instant::now();
            let send = || -> Result<_, ureq::Error> {
                let mut ask = agent.post(&self.url).header("Content-Type", "application/json");
                if !self.key.is_empty() {
                    ask = ask.header("Authorization", format!("Bearer {}", self.key));
                }
                let r = ask.config().timeout_global(Some(patience)).build().send(body)?;
                let number = |name: &str| r.headers().get(name).and_then(|v| v.to_str().ok()?.trim().parse::<u64>().ok());
                let after = number("retry-after-ms").map(Duration::from_millis).or_else(|| number("retry-after").map(Duration::from_secs));
                let (status, mut answer) = (r.status().as_u16(), r.into_body());
                let read = |events: &mut dyn BufRead| if self.own.is_some() { chat::read(events, &on, &go_on) } else { ai_live::read(events, &on, &go_on) };
                if (live.is_some() || self.own.is_some()) && answer.mime_type() == Some("text/event-stream") {
                    // Every word comes on its own, and in the end everything once more.
                    let (status, text) = read(&mut BufReader::new(answer.into_with_config().limit(64 << 20).reader()))?;
                    return Ok((status, after, text));
                }
                let text = answer.with_config().limit(4 << 20).read_to_string()?;
                // Not every one says what it sends.
                if self.own.is_some() && text.trim_start().starts_with("data:") {
                    let (status, text) = read(&mut text.as_bytes())?;
                    return Ok((status, after, text));
                }
                Ok((status, after, text))
            };
            match send() {
                Ok(v) => return Ok(v),
                Err(_) if !go_on() => return Err(AiError::Busy),
                Err(e) => {
                    log::info!("decisions: {}", crate::diag::scrub_urls(&e.to_string()));
                    let late = match &e {
                        ureq::Error::Timeout(t) => !matches!(t, ureq::Timeout::Resolve | ureq::Timeout::Connect),
                        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => false,
                        // Windows needs seconds to say that nothing listens there.
                        ureq::Error::Io(e) if matches!(e.kind(), ConnectionRefused | HostUnreachable | NetworkUnreachable | AddrNotAvailable) => false,
                        _ => began.elapsed() >= LATE,
                    };
                    if self.once && late {
                        return Err(AiError::Failed(408));
                    }
                }
            }
        }
        Err(AiError::Network)
    }
}

/// Whether the service takes this key.
pub fn check(p: Provider, key: &str) -> Result<(), AiError> {
    let key = clean_key(key).ok_or(AiError::Key)?;
    try_out(&Service::new(p, key.to_string()), &AtomicBool::new(false))
}

/// Whether there is a service at the address the user has typed that takes the key and has the model. Returns it as it is to be
/// kept ([`save_own`]).
pub fn check_own(typed: &str, model: &str, key: &str) -> Result<Own, AiError> {
    let model = model.trim();
    if model.is_empty() {
        return Err(AiError::NoModel);
    }
    let one = |endpoint: String| {
        let s = Service::own(&endpoint, key.into(), model, None, Duration::from_secs(180));
        try_out(&s, &AtomicBool::new(false)).map_err(|e| if e == AiError::Failed(200) { AiError::Form } else { e })?;
        Ok(Own { url: typed.trim().into(), model: model.into(), endpoint, form: s.own.as_ref().map_or(0, Form::now) })
    };
    at_first(typed, one)
}

/// The names of its models. None at all when it does not tell them.
pub fn own_models(typed: &str, key: &str) -> Result<Vec<String>, AiError> {
    let no_list = AtomicBool::new(false);
    match at_first(typed, |endpoint| Service::own(&endpoint, key.into(), "", None, Duration::from_secs(20)).models(&no_list)) {
        Err(AiError::Address) if no_list.into_inner() => Ok(Vec::new()),
        went => went,
    }
}

/// The first of the addresses where there is something.
fn at_first<T>(typed: &str, one: impl Fn(String) -> Result<T, AiError>) -> Result<T, AiError> {
    let mut went = Err(AiError::Address);
    for endpoint in chat::addresses(typed) {
        went = one(endpoint);
        if !matches!(went, Err(AiError::Address)) {
            break;
        }
    }
    went
}

/// Whether the service answers, with one small question.
pub(crate) fn try_out(s: &Service, stop: &AtomicBool) -> Result<(), AiError> {
    let item = Asked { name: "notepad".into(), description: "Notepad".into(), company: "Microsoft Corporation".into(), ..Default::default() };
    let place = |name: &str| Place { name: name.into(), ..Default::default() };
    let q = Questions { items: vec![item], apps: vec![place("Text editors"), place("Games")], ..Default::default() };
    let items: Vec<&Asked> = q.items.iter().collect();
    let answer = s.ask(&body(s.provider, &items, &q), stop)?;
    answers(s.provider, &items, &q, &answer).map(|_| ()).ok_or(AiError::Failed(200))
}

/// See [`Service::name_of`].
pub(crate) type NameOf<'a> = &'a (dyn Fn(&str) -> Name + Sync);
/// Product name and company of a program, from its file.
pub(crate) type About<'a> = &'a (dyn Fn(&str) -> (String, String) + Sync);

/// The service for the decisions.
pub(crate) fn service(root: &Path) -> Result<Service, AiError> {
    let p = status(root).provider;
    match own_service(root).filter(|_| p == Provider::Custom) {
        Some(s) => Ok(s),
        None => Ok(Service::new(p, open_key(&read(root), p).ok_or(AiError::NoKey)?)),
    }
}

fn own_service(root: &Path) -> Option<Service> {
    let k = read(root);
    let key = open_key(&k, Provider::Custom).unwrap_or_default();
    k.own.is_there().then(|| Service::own(&k.own.endpoint, key, &k.own.model, Some(k.own.form), OWN_PATIENCE))
}

/// The one that writes, at `url` if it is OpenAI.
pub(crate) fn writer(root: &Path, url: &str, patience: Duration) -> Option<Service> {
    match status(root).writer? {
        Provider::Custom => own_service(root),
        p => Some(Service::to(p, url, open_key(&read(root), p)?, patience).once()),
    }
}

/// Work through `parts`, several at one time. Err = the first thing that went wrong: one part without a result is no
/// reason to give up the others.
pub(crate) fn each<T: Sync>(s: &Service, parts: &[T], stop: &AtomicBool, work: &(dyn Fn(&T) -> Result<(), AiError> + Sync)) -> Result<(), AiError> {
    let (next, over, wrong) = (AtomicUsize::new(0), AtomicBool::new(false), Mutex::new(None));
    let [failed, too_many] = [0, 0].map(AtomicUsize::new);
    let run = |lane: usize| loop {
        if stop.load(Ordering::Relaxed) || over.load(Ordering::Relaxed) || next.load(Ordering::Relaxed) >= parts.len() {
            return;
        }
        if lane >= s.lanes.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let Some(part) = parts.get(next.fetch_add(1, Ordering::Relaxed)) else { return };
        match work(part) {
            Ok(()) => [&failed, &too_many].iter().for_each(|n| n.store(0, Ordering::Relaxed)),
            Err(_) if stop.load(Ordering::Relaxed) => return,
            Err(e) => {
                wrong.lock().get_or_insert(e);
                // After these it goes on with fewer at one time ([`Service::slow_down`]).
                let (n, most) = if matches!(e, AiError::Failed(429 | 529)) { (&too_many, TOO_MANY) } else { (&failed, GIVE_UP) };
                if !matches!(e, AiError::Failed(_)) || n.fetch_add(1, Ordering::Relaxed) + 1 >= most {
                    over.store(true, Ordering::Relaxed);
                }
            }
        }
    };
    std::thread::scope(|t| {
        for lane in 0..s.most.min(parts.len()) {
            let run = &run;
            t.spawn(move || run(lane));
        }
    });
    wrong.into_inner().map_or(Ok(()), Err)
}

/// As what they are named to a service. Looking up a name that is gone takes seconds: all at the same time.
pub(crate) fn told(items: &[Asked], name: NameOf) -> Vec<Name> {
    std::thread::scope(|t| {
        let one = |a: &Asked| if a.kind == ItemKind::App { Name::Public(a.name.clone()) } else { name(&a.name) };
        let all: Vec<_> = items.iter().map(|a| t.spawn(move || one(a))).collect();
        all.into_iter().map(|h| h.join().unwrap_or(Name::Withheld)).collect()
    })
}

/// Ask for a category for every item, for `size` in one request. `on` gets the answers
/// as they come, from several threads. Err = the first thing that went wrong; what was answered is good, and what has no answer can be asked again.
pub(crate) fn ask_all(
    s: &Service,
    q: &Questions,
    stop: &AtomicBool,
    name: NameOf,
    about: About,
    size: usize,
    on: &(dyn Fn(Vec<Decided>) + Sync),
) -> Result<(), AiError> {
    let (start, answered) = (Instant::now(), AtomicUsize::new(0));
    let on = |v: Vec<Decided>| {
        if !v.is_empty() && !stop.load(Ordering::Relaxed) {
            answered.fetch_add(v.len(), Ordering::Relaxed);
            on(v);
        }
    };
    let chunks: Vec<&[Asked]> = q.items.chunks(size).collect();
    let done = each(s, &chunks, stop, &|chunk: &&[Asked]| {
        let (mut none, mut ask) = (Vec::new(), Vec::new());
        for (a, name) in chunk.iter().zip(told(chunk, name)) {
            match name {
                Name::Public(_) if places(q, a).is_empty() => none.push(Decided::nothing(a, Nothing::Other)),
                Name::Public(told) => ask.push(Asked { told: Some(told), ..with_file(a, about) }),
                name => none.push(Decided::unsent(a, &name, q.local.as_ref())),
            }
        }
        on(none);
        let ask: Vec<&Asked> = ask.iter().collect();
        if ask.is_empty() {
            return Ok(());
        }
        let answer = s.ask(&body(s.provider, &ask, q), stop)?;
        on(answers(s.provider, &ask, q, &answer).ok_or(AiError::Failed(200))?);
        Ok(())
    });
    let (n, secs) = (answered.load(Ordering::Relaxed), start.elapsed().as_secs_f32());
    log::info!("decisions of {:?} for {n} of {} items in {secs:.0} s: {done:?}", s.provider, q.items.len());
    done
}

/// With what the file of a program says.
pub(crate) fn with_file(a: &Asked, about: About) -> Asked {
    let mut a = a.clone();
    if !a.file.is_empty() && a.product.is_empty() && a.company.is_empty() {
        (a.product, a.company) = about(&a.file);
    }
    a
}

#[cfg(test)]
#[path = "decide_tests.rs"]
pub(crate) mod tests;
