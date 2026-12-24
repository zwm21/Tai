//! Tests of `library.rs`: the cases of the library, which its Python version passes too, and what the port adds.

use super::*;

/// `library/cases.txt`; `tools/check.py` runs the same.
#[test]
fn the_cases_of_the_library() {
    let lib = Library::load();
    let mut wrong = Vec::new();
    let mut n = 0;
    for (i, line) in include_str!("../library/cases.txt").lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        n += 1;
        let p: Vec<&str> = line.split('\t').collect();
        let say = |f: Option<Found>| match f {
            Some(f) => (if f.sure { "apply" } else { "suggest" }, f.class),
            None => ("none", ""),
        };
        let (got, want) = match p[0] {
            "app" => {
                let f = Facts { path: p[2], description: p[3], product: p[4], company: p[5] };
                (say(lib.app(p[1], &f)), (p[6], p.get(7).copied().unwrap_or_default()))
            }
            "site" => (say(lib.site(p[1])), (p[2], p.get(3).copied().unwrap_or_default())),
            "category" => {
                let own: Vec<String> = p[3].split(' ').map(str::to_string).collect();
                let targets = lib.targets(p[2], &own);
                // A single class goes before the category it belongs to.
                (("", target_of(&targets, p[1]).unwrap().id), ("", p[4]))
            }
            other => panic!("line {}: {other}", i + 1),
        };
        if got != want {
            wrong.push(format!("line {}: {line}: got {got:?}", i + 1));
        }
    }
    assert!(n > 100, "{n} cases");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_section_is_read() {
    let lib = Library::load();
    // How many there are is up to the library: the lines of the file are counted a second way.
    let lines = |part: &str| -> Vec<Vec<&str>> {
        let from = TEXT.lines().skip_while(|l| l.strip_prefix('@') != Some(part)).skip(1);
        from.take_while(|l| !l.starts_with('@')).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split('\t').collect()).collect()
    };
    let categories = lines("classes").iter().filter(|l| !l[0].contains('.')).count();
    assert_eq!(lib.classes.len(), lines("classes").len());
    assert_eq!(lib.classes.iter().filter(|c| c.3.is_some()).count(), categories);
    assert_eq!(lib.singles().len(), lines("singles").len());
    assert!(lib.sets().all(|(_, zh, en)| !zh.is_empty() && !en.is_empty()));
    let sets: Vec<(&str, usize)> = lib.sets().map(|(id, ..)| (id, lib.targets(id, &[]).len())).collect();
    assert!(matches!(sets[..], [("general", all), ("simple", few)] if all == categories && (2..all).contains(&few)), "{sets:?}");
    assert!(lib.singles().len() >= 10 && lib.folders.len() >= 15 && lib.notgames.len() > 10, "{} {}", lib.singles().len(), lib.folders.len());
    assert!(lib.files.0.len() > 5000 && lib.products.0.len() > 3000 && lib.sites.0.len() > 6000 && !lib.starts.is_empty());
    // Every class is one of the list and belongs to a category in every set, and nothing is left over.
    let classes = lib.entries.iter().map(|e| e.class).chain(lib.kinds.iter().map(|k| k.0)).chain(lib.folders.iter().map(|f| f.class));
    let words = lib.words.iter().map(|w| w.1).filter(|w| !matches!(*w, "-" | "own" | "same"));
    for class in classes.chain(words) {
        assert!(lib.has_class(class), "{class}");
        for (set, ..) in lib.sets() {
            assert!(target_of(&lib.targets(set, &[]), class).is_some(), "{class} in {set}");
        }
    }
    // An id nobody knows any more changes nothing.
    assert_eq!(lib.targets("gone", &["gone".into()]), lib.targets("general", &[]));
    for t in lib.targets("simple", &[]).iter().chain(&lib.targets("general", &[])).chain(lib.singles()) {
        assert!((1..=crate::cat_io::EMOJI_COUNT).contains(&t.icon) && t.color.len() == 7 && t.color.starts_with('#'), "{t:?}");
        assert!(!t.zh.is_empty() && !t.en.is_empty() && !t.key.is_empty(), "{t:?}");
    }
}

#[test]
fn reasons() {
    let lib = Library::load();
    let app = |name: &str, path: &str, description: &str| lib.app(name, &Facts { path, description, ..Default::default() }).unwrap().reason;
    assert_eq!(app("WINWORD.EXE", "", ""), "name");
    assert_eq!(app("some game", r"D:\steamapps\common\Some\some game.exe", ""), "folder:Steam");
    assert_eq!(app("launcher42", "", "Visual Studio Code 1.2"), "product");
    assert_eq!(app("infuse", "", ""), "similar");
    assert_eq!(app("X-Win64-Shipping", "", ""), "engine");
    assert_eq!(lib.site("m.bilibili.com").unwrap().reason, "domain:bilibili.com");
    assert_eq!(lib.site("jobs.example.com").unwrap().reason, "word");
}

#[test]
fn small_helpers() {
    assert!(has("the wps office", "wps") && !has("thewps", "wps") && !has("wps2", "wps") && has("xkingsoftx", "kingsoft"));
    assert_eq!(norm("Notepad++ (x64)"), "notepad++x64");
    assert_eq!(shorter(" Some Product 2025 (64-bit) "), ["Some Product 2025 (64-bit)", "Some Product 2025", "Some Product"]);
    assert_eq!(shorter("abc 1.2"), ["abc 1.2"]);
    assert!(shorter("abc").is_empty() && shorter("").is_empty());
    assert_eq!(without_profile(r"c:\users\huawei\desktop\"), r"desktop\");
    assert_eq!(without_profile(r"d:\users of tai\x\"), r"d:\users of tai\x\");
    assert_eq!(without_profile(""), "");
    assert_eq!(split_flag("dev.code!"), Some(("dev.code", b'!')));
    assert!(split_flag("dev.code").is_none() && split_flag("").is_none());
}
