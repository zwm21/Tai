//! 让 AI 判断 from the click to the last answer, for everything without a category that the library is not sure of:
//!
//! 1. A category for each one, by its name (`decide.rs`). Names of the local network stay here and go where addresses go.
//! 2. What nobody could tell: the start page of a website says what it is (`start_page.rs`). Costs nothing.
//! 3. What is still not clear is put to a model that writes: it knows more of them (`extend.rs`).
//! 4. New categories for what fits into none (`extend.rs`).
//! 5. What is left gets the most likely one, also when it is not very likely, and else the one the library has thought of.
//!    What nobody can tell or nothing fits goes into the category for the rest.
//!
//! 3 and 4 need a service that writes: OpenAI or the user's own. Nothing is written: the answers go into the list of 整理未分类.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;

use crate::decide::{self, About, AiError, By, Decided, NameOf, Nothing, Service, CHUNK};
use crate::extend::{self, Model, Step, Unit, FEWER, MANY};
use crate::sort_log::ItemKind;
use crate::sorter::{Asked, Goal, Idea, Questions, Share};
use crate::start_page::Pages;
use crate::webserver::Name;

/// Pages read at one time, and those of them that are shown.
const READERS: usize = 32;
const SHOWN: usize = 8;
/// A new category has to hold so many.
const FEW: usize = 3;
/// With more of them without an answer it is the service, not the items.
const BAD: usize = 8;

/// What a run tells. The page gets it as it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum News {
    At(Step),
    /// This is known about them now. "" = nothing.
    Found { found: Vec<(ItemKind, i64, String)> },
    /// The new categories.
    Ideas { ideas: Vec<Idea> },
    Decided { items: Vec<Decided> },
}

/// What went wrong. `writer`: with the model that writes, whatever service decides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wrong {
    pub error: AiError,
    pub writer: bool,
}

fn own(error: AiError) -> Wrong {
    Wrong { error, writer: false }
}

type Key = (ItemKind, i64);

fn key(a: &Asked) -> Key {
    (a.kind, a.id)
}

#[derive(Debug, Clone)]
struct Fact {
    text: String,
    /// By a model, not by the start page.
    told: bool,
}

/// What was found out since Tai was started, by process name or domain: every answer costs money.
#[derive(Default)]
pub struct Known {
    facts: Mutex<HashMap<(ItemKind, String), Fact>>,
    /// These a model does not know. Another one can be asked.
    missed: Mutex<HashSet<(ItemKind, String, String)>>,
    /// After a stop the last answers are still on their way: the next run waits for them.
    asking: Mutex<()>,
}

impl Known {
    fn text(&self, a: &Asked) -> Option<String> {
        self.facts.lock().get(&(a.kind, a.name.clone())).map(|f| f.text.clone())
    }

    fn put(&self, a: &Asked, text: &str, told: bool) {
        self.facts.lock().insert((a.kind, a.name.clone()), Fact { text: text.into(), told });
    }

    fn miss(&self, a: &Asked, model: &str) {
        self.missed.lock().insert((a.kind, a.name.clone(), model.into()));
    }

    /// The model can still say something about it.
    fn open(&self, a: &Asked, model: &str) -> bool {
        let told = self.facts.lock().get(&(a.kind, a.name.clone())).is_some_and(|f| f.told);
        !told && !self.missed.lock().contains(&(a.kind, a.name.clone(), model.into()))
    }
}

/// Gives new ideas their key and look, without those there are ([`crate::db::Db::dress_ideas`]).
pub type Dress<'a> = &'a dyn Fn(Vec<Idea>) -> anyhow::Result<Vec<Idea>>;

/// `q`: what is asked, with the new categories of before. `thought`: it goes on with a run that has thought of these already.
/// Err = what went wrong; then what has got no answer can be asked again, and what was found out until then is still known.
#[allow(clippy::too_many_arguments)]
pub fn run(root: &Path, model: &Model, q: Questions, thought: bool, shares: &[Share], known: &Known, stop: &AtomicBool, about: About, dress: Dress, on: &(dyn Fn(News) + Sync)) -> Result<(), Wrong> {
    let s = decide::service(root).map_err(own)?;
    let writer = extend::service(root);
    let own = writer.as_ref().and_then(Service::model).map(|id| Model { id: id.into(), ..Default::default() });
    let model = own.as_ref().unwrap_or(model);
    let pages = Pages::new();
    let (works, parts, spent, rest) = Default::default();
    let (name, page) = (|d: &str| s.name_of(d), |host: &str| pages.about(host));
    let all = Run { s: &s, writer: writer.as_ref(), model, thought, known, stop, about, name: &name, page: &page, on, works, parts, spent, rest };
    let (n, start) = (q.items.len(), Instant::now());
    let done = all.go(q, shares, dress);
    all.tell_cost();
    let rest = all.rest.load(Ordering::Relaxed);
    log::info!("AI run over {n} items ({}) in {:.0} s, {rest} to the rest: {done:?}", model.id, start.elapsed().as_secs_f32());
    done
}

struct Run<'a> {
    s: &'a Service,
    writer: Option<&'a Service>,
    model: &'a Model,
    thought: bool,
    known: &'a Known,
    stop: &'a AtomicBool,
    about: About<'a>,
    name: NameOf<'a>,
    page: &'a (dyn Fn(&str) -> Option<String> + Sync),
    on: &'a (dyn Fn(News) + Sync),
    /// The service has decided about something.
    works: AtomicBool,
    parts: AtomicUsize,
    /// Told last.
    spent: Mutex<f64>,
    /// So many have gone to the rest.
    rest: AtomicUsize,
}

/// What has no category yet, most time first, and what of it nobody can tell.
struct Left {
    items: Vec<Asked>,
    unclear: HashSet<Key>,
}

impl Left {
    /// `answers`: what came out for some of them, None = a category.
    fn take(&mut self, answers: &HashMap<Key, Option<Nothing>>) {
        self.items.retain(|a| !matches!(answers.get(&key(a)), Some(None | Some(Nothing::Unsent))));
        self.unclear.retain(|k| !matches!(answers.get(k), Some(None | Some(Nothing::Unsent | Nothing::Other))));
    }

    /// The same names together. `titled`: only those with the same titles of pages.
    fn units(&self, titled: bool, which: impl Fn(&Asked) -> bool) -> Vec<Unit<'_>> {
        let (mut out, mut at) = (Vec::<Unit>::new(), HashMap::new());
        for (i, a) in self.items.iter().enumerate().filter(|x| self.unclear.contains(&key(x.1)) && which(x.1)) {
            let name = a.told.as_ref().unwrap_or(&a.name).to_lowercase();
            let n = *at.entry((a.kind, name, if titled { &a.pages[..] } else { &[] })).or_insert(out.len());
            match out.get_mut(n) {
                Some(u) => u.all.push(i),
                None => out.push(Unit { lead: a, all: vec![i] }),
            }
        }
        out
    }
}

/// With another one the others can still have their answers.
fn is_over(e: AiError) -> bool {
    !matches!(e, AiError::Failed(_))
}

impl Run<'_> {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn at(&self, s: Step) {
        (self.on)(News::At(s));
        self.tell_cost();
    }

    fn tell_cost(&self) {
        let mut told = self.spent.lock();
        let dollars = self.s.spent() + self.writer.map_or(0.0, Service::spent);
        if dollars > *told {
            *told = dollars;
            (self.on)(News::At(Step::Spent { dollars }));
        }
    }

    fn tell_answers(&self, items: Vec<Decided>) {
        self.rest.fetch_add(items.iter().filter(|d| d.by == By::Rest).count(), Ordering::Relaxed);
        if !items.is_empty() {
            (self.on)(News::Decided { items });
        }
    }

    /// Ask for a category once. Told is what gets one, and at last everything gets one. Err = it is the service: with a
    /// few without an answer it is these, and it goes on.
    fn decide(&self, q: &Questions) -> Result<HashMap<Key, Option<Nothing>>, Wrong> {
        let (all, answers) = (q.items.len(), Mutex::new(HashMap::new()));
        let guesses: HashMap<Key, &Goal> = q.items.iter().filter_map(|a| Some((key(a), a.guess.as_ref()?))).collect();
        self.at(Step::Decide { done: 0, all });
        let on = |v: Vec<Decided>| {
            if v.iter().any(|d| !matches!(d.by, By::Local | By::Withheld)) {
                self.works.store(true, Ordering::Relaxed);
            }
            let done = {
                let mut m = answers.lock();
                m.extend(v.iter().map(|d| ((d.kind, d.id), d.nothing)));
                m.len()
            };
            let over = v.into_iter().filter(|d| q.last || matches!(d.nothing, None | Some(Nothing::Unsent)));
            let closed = |d: Decided| {
                let guess = guesses.get(&(d.kind, d.id)).copied();
                d.or(guess, &q.rest)
            };
            self.tell_answers(over.map(closed).collect());
            self.at(Step::Decide { done, all });
        };
        let ask = |q: &Questions, size: usize| decide::ask_all(self.s, q, self.stop, self.name, self.about, size, &on);
        let (mut went, mut down) = (ask(q, if self.s.is_small() { FEWER } else { CHUNK }), false);
        if went.is_err_and(|e| !is_over(e)) && !self.stopped() {
            // The service does not take one of them: the others of its request are asked without it.
            let items: Vec<Asked> = q.items.iter().filter(|a| !answers.lock().contains_key(&key(a))).cloned().collect();
            let before = answers.lock().len();
            went = ask(&Questions { items, apps: q.apps.clone(), sites: q.sites.clone(), local: q.local.clone(), rest: q.rest.clone(), last: q.last }, 1);
            // Not one answer: is it the service, or are it these few? If it is the service they stay open.
            let silent = !self.works.load(Ordering::Relaxed)
                || q.last && answers.lock().len() == before && matches!(went, Err(AiError::Failed(408 | 500..=599)));
            down = silent && went.is_err_and(|e| !is_over(e)) && decide::try_out(self.s, self.stop).is_err() && !self.stopped();
        }
        let answers = answers.into_inner();
        match went {
            Err(e) if is_over(e) || down || all - answers.len() > BAD => Err(own(e)),
            _ => Ok(answers),
        }
    }

    fn go(&self, mut q: Questions, shares: &[Share], dress: Dress) -> Result<(), Wrong> {
        for a in &mut q.items {
            a.what = self.known.text(a);
        }
        let answers = self.decide(&q)?;
        let items = std::mem::take(&mut q.items);
        let mut left = Left { unclear: items.iter().map(key).collect(), items };
        left.take(&answers);
        let (mut open, mut here) = (Vec::new(), Vec::new());
        for part in left.items.chunks(32) {
            if self.stopped() {
                return Ok(());
            }
            for (a, name) in part.iter().zip(decide::told(part, self.name)) {
                match name {
                    Name::Public(told) => open.push(Asked { told: Some(told), ..decide::with_file(a, self.about) }),
                    name => here.push(Decided::unsent(a, &name, q.local.as_ref()).or(a.guess.as_ref(), &q.rest)),
                }
            }
        }
        left.items = open;
        self.tell_answers(here);

        if self.read_pages(&mut left) {
            q.items = left.items.iter().filter(|a| left.unclear.contains(&key(a)) && a.what.is_some()).cloned().collect();
            left.take(&self.decide(&q)?);
        }
        if left.items.is_empty() || self.stopped() {
            return Ok(());
        }

        let went = self.writer.map_or(Ok(()), |w| self.describe(w, &mut left));
        self.learn(&mut left);
        q.items = std::mem::take(&mut left.items);
        if self.stopped() {
            return Ok(());
        }
        if let Err(error) = went {
            // It can go on later. What is known by now is of use already.
            q.items.retain(|a| !left.unclear.contains(&key(a)) || a.what.as_ref().is_some_and(|w| !w.is_empty()));
            if !q.items.is_empty() {
                let _ = self.decide(&q);
            }
            return Err(Wrong { error, writer: true });
        }
        if let Some(writer) = self.writer.filter(|_| !self.thought && q.items.len() >= FEW) {
            match extend::think(writer, self.model, &q, shares, self.stop, &|s| self.at(s)) {
                Ok(ideas) => {
                    let ideas = dress(ideas).unwrap_or_else(|e| {
                        log::warn!("new categories: {e:#}");
                        Vec::new()
                    });
                    q.add(&ideas);
                    (self.on)(News::Ideas { ideas });
                }
                Err(error) if is_over(error) && !self.stopped() => return Err(Wrong { error, writer: true }),
                // The others get their category all the same.
                Err(e) => log::warn!("new categories: {e:?}"),
            }
        }
        if self.stopped() {
            return Ok(());
        }
        for a in &mut q.items {
            a.clear = !left.unclear.contains(&key(a));
        }
        q.last = true;
        self.finish(q)
    }

    /// Every one of them gets an answer.
    fn finish(&self, mut q: Questions) -> Result<(), Wrong> {
        let answers = self.decide(&q)?;
        q.items.retain(|a| !answers.contains_key(&key(a)));
        if !self.stopped() {
            self.tell_answers(q.items.iter().map(|a| Decided::nothing(a, Nothing::Unknown).or(a.guess.as_ref(), &q.rest)).collect());
        }
        Ok(())
    }

    /// Also what the run of before has found meanwhile.
    fn learn(&self, left: &mut Left) {
        for a in left.items.iter_mut().filter(|a| left.unclear.contains(&key(a))) {
            a.what = self.known.text(a).or(a.what.take());
        }
    }

    /// What websites say about themselves. True = some do.
    fn read_pages(&self, left: &mut Left) -> bool {
        let units = left.units(false, |a| a.kind == ItemKind::Site && a.what.is_none());
        let all: usize = units.iter().map(|u| u.all.len()).sum();
        if all == 0 {
            return false;
        }
        self.at(Step::Pages { done: 0, all });
        let (next, done, found) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(Vec::new()));
        let read = |reader: usize| {
            while let Some(u) = units.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| !self.stopped()) {
                let host = u.lead.told.as_ref().unwrap_or(&u.lead.name);
                let part = (reader < SHOWN).then(|| self.parts.fetch_add(1, Ordering::Relaxed));
                if let Some(part) = part {
                    self.at(Step::Ask { part, items: vec![key(u.lead)] });
                    self.at(Step::Open { part, url: format!("https://{host}/") });
                }
                if let Some(text) = (self.page)(host) {
                    self.tell(&left.items, u, &text, false);
                    found.lock().push((u.all.clone(), text));
                }
                if let Some(part) = part {
                    self.at(Step::Over { part });
                }
                self.at(Step::Pages { done: done.fetch_add(u.all.len(), Ordering::Relaxed) + u.all.len(), all });
            }
        };
        std::thread::scope(|t| {
            for reader in 0..READERS.min(units.len()) {
                let read = &read;
                t.spawn(move || read(reader));
            }
        });
        let found = found.into_inner();
        put(&mut left.items, &found);
        !found.is_empty()
    }

    /// It is known now what `u` is, "" = the model does not know. `told`: it was the model.
    fn tell(&self, items: &[Asked], u: &Unit, text: &str, told: bool) {
        for a in u.all.iter().map(|i| &items[*i]) {
            if text.is_empty() {
                self.known.miss(a, &self.model.id);
            } else {
                self.known.put(a, text, told);
            }
        }
        // What its own page says is better than nothing.
        let own = |a: &Asked| if text.is_empty() { a.what.clone().unwrap_or_default() } else { text.to_string() };
        (self.on)(News::Found { found: u.all.iter().map(|i| (items[*i].kind, items[*i].id, own(&items[*i]))).collect() });
    }

    /// Let the model say what is not clear. Err = it is no use to go on now.
    fn describe(&self, writer: &Service, left: &mut Left) -> Result<(), AiError> {
        let open = |left: &Left| left.units(true, |a| self.known.open(a, &self.model.id)).len();
        if open(left) == 0 {
            return Ok(());
        }
        let _one = loop {
            if let Some(g) = self.known.asking.try_lock_for(Duration::from_millis(100)) {
                break g;
            }
            if self.stopped() {
                return Ok(());
            }
        };
        // What has got no answer is asked for once more, with fewer in one request.
        let sizes = if writer.is_small() { [FEWER, 1] } else { [MANY, FEWER] };
        for size in sizes {
            self.learn(left);
            let units = left.units(true, |a| self.known.open(a, &self.model.id));
            if units.is_empty() || self.stopped() {
                break;
            }
            let answered = AtomicBool::new(false);
            let keep = |v: Vec<(usize, String)>| {
                answered.store(true, Ordering::Relaxed);
                v.iter().for_each(|(n, text)| self.tell(&left.items, &units[*n], text, true));
            };
            let went = extend::describe(writer, self.model, &units, size, &self.parts, self.stop, &keep, &|s| self.at(s));
            if let Err(e) = went {
                // One or two requests can fail because of a single item each: with fewer in one the others get their answers.
                let none = !answered.load(Ordering::Relaxed) && units.len() > 2 * sizes[0];
                if is_over(e) || ((size == sizes[1] || none) && open(left) > BAD) {
                    return Err(e);
                }
            }
        }
        Ok(())
    }
}

fn put(items: &mut [Asked], found: &[(Vec<usize>, String)]) {
    for (all, text) in found {
        for i in all {
            items[*i].what = Some(text.clone());
        }
    }
}

#[cfg(test)]
#[path = "ai_run_tests.rs"]
mod tests;
