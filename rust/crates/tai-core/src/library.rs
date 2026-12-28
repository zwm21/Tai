//! The category library: which class a program or website belongs to. The entries are in `library/tai-library.txt`, the
//! format and the order of the look-up in `library/README.md`; `library/tools/classify.py` does the same, and
//! `library/cases.txt` is the test for both.
//!
//! It is read when it is needed: a Tai that sorts nothing by itself does not keep it in memory.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;

use crate::filter::is_installer;

static TEXT: &str = include_str!("../library/tai-library.txt");

/// What is known about a program besides its name.
#[derive(Debug, Clone, Copy, Default)]
pub struct Facts<'a> {
    /// With the file name.
    pub path: &'a str,
    pub description: &'a str,
    pub product: &'a str,
    pub company: &'a str,
}

/// The class of an item.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub class: &'static str,
    /// False: only a suggestion.
    pub sure: bool,
    /// `code` or `code:text`, for `sort.why.*` of the page.
    pub reason: String,
}

fn found(class: &'static str, sure: bool, reason: impl Into<String>) -> Option<Found> {
    Some(Found { class, sure, reason: reason.into() })
}

/// A category that is made for classes.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: &'static str,
    /// The classes and first halves of classes it stands for, `a+b`: the key of `CategoryClassModels`.
    pub key: String,
    pub zh: &'static str,
    pub en: &'static str,
    pub color: &'static str,
    /// Number of the emoji.
    pub icon: u32,
}

impl Target {
    pub fn holds(&self, class: &str) -> bool {
        self.key.split('+').any(|k| k == class)
    }
}

/// A line of a section of names.
struct Entry {
    class: &'static str,
    /// `!` = applied, `?` = only suggested.
    flag: u8,
    /// Words of which one must be in the facts, split by `/`.
    need: &'static str,
}

impl Entry {
    fn clear(&self) -> bool {
        self.flag == b'!' && self.need.is_empty()
    }

    /// A second fact. A word that is part of the name itself proves nothing.
    fn fits(&self, facts: &str, name: &str) -> bool {
        let name = name.to_lowercase();
        self.flag == b'!' && self.need.split('/').any(|w| !w.is_empty() && has(facts, w) && !has(&name, w))
    }
}

/// Names and the number of what they stand for, sorted. Several of one name keep their order.
#[derive(Default)]
struct Names(Vec<(&'static str, u16)>);

impl Names {
    fn get(&self, name: &str) -> impl Iterator<Item = usize> + '_ {
        let from = self.0.partition_point(|x| x.0 < name);
        let to = from + self.0[from..].partition_point(|x| x.0 == name);
        self.0[from..to].iter().map(|x| x.1 as usize)
    }
}

struct Folder {
    class: &'static str,
    part: &'static str,
    launcher: &'static str,
    /// Split by `;`.
    but_not: &'static str,
}

struct Set {
    id: &'static str,
    zh: &'static str,
    en: &'static str,
    /// Empty: every category of its own.
    joins: Vec<Target>,
}

pub struct Library {
    /// Class or category, name in Chinese, in English; a category also has a colour and an icon.
    classes: Vec<(&'static str, &'static str, &'static str, Option<(&'static str, u32)>)>,
    sets: Vec<Set>,
    singles: Vec<Target>,
    entries: Vec<Entry>,
    files: Names,
    products: Names,
    /// Longest first.
    starts: Vec<(&'static str, u16)>,
    folders: Vec<Folder>,
    notgames: HashSet<&'static str>,
    /// Domains and the number in `kinds`.
    sites: Names,
    /// Class and flag of a line of domains.
    kinds: Vec<(&'static str, u8)>,
    /// First words of a host and their class, `own`, `same` or `-`.
    words: Vec<(&'static str, &'static str)>,
}

/// A Latin word of up to four letters has to stand alone, others may be part of a word.
fn has(facts: &str, word: &str) -> bool {
    if word.len() > 4 || !word.is_ascii() {
        return facts.contains(word);
    }
    let part = |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let bytes = facts.as_bytes();
    facts.match_indices(word).any(|(i, _)| !part(i.checked_sub(1).and_then(|i| bytes.get(i))) && !part(bytes.get(i + word.len())))
}

/// Without `C:\Users\<name>\`: the name of the user proves nothing.
fn without_profile(folder: &str) -> &str {
    let rest = folder.split_at_checked(2).filter(|(drive, _)| drive.ends_with(':')).and_then(|(_, r)| r.strip_prefix("\\users\\"));
    rest.and_then(|r| r.split_once('\\')).filter(|(user, _)| !user.is_empty()).map_or(folder, |(_, r)| r)
}

/// A product name without spaces and signs. `+` and `#` count: "Notepad++" is not "Notepad".
fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric() || matches!(c, '+' | '#')).collect()
}

/// The text, then without a version, a number of bits or something in brackets at its end. Three Latin letters say
/// nothing.
fn shorter(text: &str) -> Vec<String> {
    static VERSION: OnceLock<Regex> = OnceLock::new();
    let version = VERSION.get_or_init(|| Regex::new(r"(?i)[\s\-_]*(\([^()]*\)|\bv?\d[\d.]*|x64|x86|(64|32)-?bit)$").expect("regex"));
    let says_nothing = |t: &str| norm(t).chars().count() <= if t.chars().any(|c| c > '\u{2e7f}') { 1 } else { 3 };
    let mut out = Vec::new();
    let mut text = text.trim().to_string();
    while !says_nothing(&text) {
        let cut = version.replace(&text, "").trim().to_string();
        let same = cut == text;
        out.push(std::mem::replace(&mut text, cut));
        if same {
            break;
        }
    }
    out
}

/// The parts in one order, whatever that of the file.
fn key_of(parts: &str) -> String {
    let mut v: Vec<&str> = parts.split(' ').filter(|p| !p.is_empty()).collect();
    v.sort_unstable();
    v.join("+")
}

fn icon(s: &str) -> u32 {
    s.parse().unwrap_or(1)
}

impl Library {
    pub fn load() -> Self {
        Self::parse(TEXT)
    }

    /// A line that is not as it should be is left out: the build script checks them.
    fn parse(text: &'static str) -> Self {
        let mut l = Library {
            classes: Vec::new(),
            sets: Vec::new(),
            singles: Vec::new(),
            entries: Vec::new(),
            files: Names::default(),
            products: Names::default(),
            starts: Vec::new(),
            folders: Vec::new(),
            notgames: HashSet::new(),
            sites: Names::default(),
            kinds: Vec::new(),
            words: Vec::new(),
        };
        let mut part = "";
        for line in text.lines() {
            if let Some(p) = line.strip_prefix('@') {
                part = p;
                continue;
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&'static str> = line.split('\t').collect();
            let target = |f: &[&'static str]| Target { id: f[0], key: key_of(f[5]), zh: f[1], en: f[2], color: f[3], icon: icon(f[4]) };
            match (part, f.len()) {
                ("classes", 3) => l.classes.push((f[0], f[1], f[2], None)),
                ("classes", 5) => l.classes.push((f[0], f[1], f[2], Some((f[3], icon(f[4]))))),
                ("sets", 3) => l.sets.push(Set { id: f[0], zh: f[1], en: f[2], joins: Vec::new() }),
                ("sets", 7) => {
                    if let Some(s) = l.sets.last_mut() {
                        s.joins.push(target(&f[1..]));
                    }
                }
                ("singles", 6) => l.singles.push(target(&f)),
                ("files" | "products", 3) => {
                    let Some((class, flag)) = split_flag(f[0]) else { continue };
                    let n = l.entries.len() as u16;
                    l.entries.push(Entry { class, flag, need: f[1] });
                    for k in f[2].split(';') {
                        match k.strip_suffix('*') {
                            Some(start) => l.starts.push((start, n)),
                            None if part == "files" => l.files.0.push((k, n)),
                            None => l.products.0.push((k, n)),
                        }
                    }
                }
                ("folders", 4) => l.folders.push(Folder { class: f[0], part: f[1], launcher: f[2], but_not: f[3] }),
                ("notgames", 1) => l.notgames.extend(f[0].split(';')),
                ("sites", 2) => {
                    let Some(kind) = split_flag(f[0]) else { continue };
                    let n = l.kinds.len() as u16;
                    l.kinds.push(kind);
                    l.sites.0.extend(f[1].split(' ').map(|d| (d, n)));
                }
                ("hostwords", 2) => l.words.extend(f[1].split(' ').map(|w| (w, f[0]))),
                _ => {}
            }
        }
        for names in [&mut l.files, &mut l.products, &mut l.sites] {
            names.0.sort_by_key(|x| x.0);
        }
        l.starts.sort_by_key(|s| std::cmp::Reverse(s.0.chars().count()));
        l
    }

    /// The entries of a name: a file name letter by letter, a product name without spaces and signs.
    fn known(&self, name: &str) -> Vec<&Entry> {
        self.files.get(&name.to_lowercase()).chain(self.products.get(&norm(name))).map(|i| &self.entries[i]).collect()
    }

    /// The class of a program. `process`: its file name, with or without `.exe`.
    pub fn app(&self, process: &str, f: &Facts) -> Option<Found> {
        let key = process.trim();
        let key = match key.len().checked_sub(4).and_then(|n| key.split_at_checked(n)) {
            Some((name, ext)) if ext.eq_ignore_ascii_case(".exe") => name,
            _ => key,
        };
        let lower = key.to_lowercase();
        let entries = self.known(key);
        // 1. A clear name, before everything else.
        if let Some(e) = entries.iter().find(|e| e.clear()) {
            return found(e.class, true, "name");
        }
        // 2. Installers and updaters are left alone.
        if is_installer(key, f.description, f.path) {
            return None;
        }
        // The second fact is in what the program says about itself or in its folder. The file name proves nothing.
        let path = f.path.to_lowercase().replace('/', "\\");
        let folder = &path[..path.rfind('\\').map_or(0, |i| i + 1)];
        let facts = [f.description, f.product, f.company, without_profile(folder)].join("\n").to_lowercase();
        let sure = entries.iter().find(|e| e.fits(&facts, key));
        // 3. The folder of a game launcher, before every name that is short or shared. The few that launchers sell too
        // come first.
        if sure.is_none() || !self.notgames.contains(lower.as_str()) {
            let hit = |x: &&Folder| folder.contains(x.part) && !x.but_not.split(';').any(|n| !n.is_empty() && folder.contains(n));
            if let Some(x) = self.folders.iter().find(hit) {
                return found(x.class, true, format!("folder:{}", x.launcher));
            }
        }
        // 4. A short or shared name with a second fact, then the start of a name.
        if let Some(e) = sure {
            return found(e.class, true, "name");
        }
        let start = self.starts.iter().find(|s| lower.starts_with(s.0)).map(|s| (&self.entries[s.1 as usize], s.0));
        if let Some((e, _)) = start.filter(|(e, begin)| e.clear() || e.fits(&facts, begin)) {
            return found(e.class, true, "name");
        }
        // 5. What the program says about itself is the name of a known product.
        let texts: Vec<String> = [f.description, f.product].iter().flat_map(|t| shorter(t)).collect();
        let said: Vec<(&Entry, &str)> = texts.iter().flat_map(|t| self.known(t).into_iter().map(move |e| (e, t.as_str()))).collect();
        if let Some((e, _)) = said.iter().find(|(e, name)| e.clear() || e.fits(&facts, name)) {
            return found(e.class, false, "product");
        }
        // 6. A short or shared name and nothing else.
        if let Some(e) = entries.first().copied().or(start.map(|s| s.0)).or(said.first().map(|s| s.0)) {
            return found(e.class, false, "similar");
        }
        // 7. The usual file name of a program made with the Unreal Engine.
        let unreal = ["-win64-shipping", "-wingdk-shipping", "-win32-shipping"].iter().any(|x| lower.ends_with(x));
        if unreal { found(self.classes.iter().find(|c| c.0 == "game.play")?.0, false, "engine") } else { None }
    }

    /// The class of a website; `host` can have a port.
    pub fn site(&self, host: &str) -> Option<Found> {
        let host = host.trim().trim_end_matches('.').to_lowercase();
        let host = match host.rsplit_once(':') {
            Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
            _ => host.as_str(),
        };
        let labels: Vec<&str> = host.split('.').collect();
        let last = labels.last().copied().unwrap_or_default();
        if labels.len() < 2 || host.starts_with('[') || (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        for i in 0..labels.len() - 1 {
            let domain = labels[i..].join(".");
            let Some(kind) = self.sites.get(&domain).next() else { continue };
            let (class, flag) = self.kinds[kind];
            let below = &labels[..i];
            let one = |what: &str| below.len() == 1 && self.word_of(below[0]) == Some(what);
            let own = below.is_empty() || one("own");
            let at = || format!("domain:{domain}");
            if flag == b'=' {
                return if own { found(class, true, at()) } else { None };
            }
            // jobs.example.com is not what example.com is
            match self.word(below) {
                Some("-") => return None,
                Some(word) if top(word) != top(class) => return found(word, false, "word"),
                _ => {}
            }
            return found(class, flag != b'?' && (flag == b'!' || own || one("same")), at());
        }
        match self.word(&labels[..labels.len() - 2]) {
            None | Some("-") => None,
            Some(word) => found(word, false, "word"),
        }
    }

    fn word_of(&self, label: &str) -> Option<&'static str> {
        self.words.iter().find(|w| w.0 == label).map(|w| w.1)
    }

    /// The class of the first label that says what the page is for, "-" for pages of the staff in any place.
    fn word(&self, labels: &[&str]) -> Option<&'static str> {
        let words = labels.iter().flat_map(|l| [*l, l.split('-').next().unwrap_or_default()]);
        let found: Vec<&'static str> = words.filter_map(|w| self.word_of(w)).filter(|c| !matches!(*c, "own" | "same")).collect();
        if found.contains(&"-") { Some("-") } else { found.first().copied() }
    }

    /// The categories of a set, and of [`Library::singles`] those with the ids `own`. An unknown set is the first one.
    pub fn targets(&self, set: &str, own: &[String]) -> Vec<Target> {
        let mut out: Vec<Target> = match self.sets.iter().find(|s| s.id == set) {
            Some(s) if !s.joins.is_empty() => s.joins.clone(),
            _ => {
                let one = |c: &(&'static str, &'static str, &'static str, Option<(&'static str, u32)>)| {
                    c.3.map(|(color, icon)| Target { id: c.0, key: c.0.into(), zh: c.1, en: c.2, color, icon })
                };
                self.classes.iter().filter_map(one).collect()
            }
        };
        out.extend(self.singles.iter().filter(|s| own.iter().any(|id| id == s.id)).cloned());
        out
    }

    /// The sets there are: id, name in Chinese, in English.
    pub fn sets(&self) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> + '_ {
        self.sets.iter().map(|s| (s.id, s.zh, s.en))
    }

    /// The categories of the first set of which some of `targets` hold several: `dev` for one that is `dev+office`.
    pub fn parts_of(&self, targets: &[Target]) -> Vec<Target> {
        let mut out = self.targets("", &[]);
        out.retain(|p| targets.iter().any(|t| t.key != p.key && t.holds(&p.key)));
        out
    }

    /// What the categories for the same classes are called in all sets, in Chinese and English.
    pub fn names_of(&self, key: &str) -> Vec<&'static str> {
        let all = self.sets.iter().flat_map(|s| self.targets(s.id, &[]));
        all.filter(|t| t.key == key).flat_map(|t| [t.zh, t.en]).collect()
    }

    /// What a target is for, in English: its name, and those of its classes that no other one of `targets` takes.
    pub fn meaning(&self, targets: &[Target], key: &str) -> String {
        let Some(own) = targets.iter().find(|t| t.key == key) else { return String::new() };
        let its = |class: &str| class.contains('.') && target_of(targets, class).is_some_and(|t| t.key == key);
        let parts: Vec<&str> = self.classes.iter().filter(|c| its(c.0) && c.2 != own.en).map(|c| c.2).collect();
        if parts.is_empty() { own.en.to_string() } else { format!("{}: {}", own.en, parts.join(", ")) }
    }

    /// Classes that can be categories of their own.
    pub fn singles(&self) -> &[Target] {
        &self.singles
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.classes.iter().any(|c| c.0 == class)
    }
}

/// The target of a class: one for just this class goes before that of its first half.
pub fn target_of<'a>(targets: &'a [Target], class: &str) -> Option<&'a Target> {
    targets.iter().find(|t| t.holds(class)).or_else(|| targets.iter().find(|t| t.holds(top(class))))
}

fn top(class: &str) -> &str {
    class.split('.').next().unwrap_or_default()
}

/// `dev.code!` -> class and flag.
fn split_flag(s: &'static str) -> Option<(&'static str, u8)> {
    let flag = *s.as_bytes().last()?;
    flag.is_ascii_punctuation().then(|| (&s[..s.len() - 1], flag))
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
