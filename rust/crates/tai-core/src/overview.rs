//! `Overview` in the settings: the overview as the user has arranged it. The page alone knows what is in it
//! (`components/overview/board.ts`); here only the names of the categories and apps a card counts are kept up to date.
//! They are names and not ids: those change with an import, and SQLite gives the id of a deleted category to the next one.

use serde_json::Value;

use crate::app_names::same_name;
use crate::db::Db;
use crate::rules::RuleKind;

/// How many cards the user has made, for the log. None = the overview is as it comes.
pub fn own_cards(overview: &Value) -> Option<usize> {
    let of = overview.as_object()?;
    Some(of.get("cards").and_then(Value::as_object).map_or(0, |c| c.len()))
}

/// Runs over the lists `key` ("cats" or "items") of all cards that are about apps or about websites.
fn names(overview: &mut Value, kind: RuleKind, key: &str, to: impl Fn(&str) -> Option<String>) {
    let cards = overview.get_mut("cards").and_then(Value::as_object_mut);
    for data in cards.into_iter().flat_map(|c| c.values_mut()).filter_map(|c| c.get_mut("data")?.as_array_mut()).flatten() {
        let web = matches!(data.get("m").and_then(Value::as_str), Some("web" | "sites" | "pages"));
        if web != (kind == RuleKind::Site) {
            continue;
        }
        let Some(list) = data.get_mut(key).and_then(Value::as_array_mut) else { continue };
        let mut out: Vec<Value> = Vec::with_capacity(list.len());
        for v in list.drain(..) {
            let v = v.as_str().and_then(&to).map_or(v, Value::String);
            if !out.contains(&v) {
                out.push(v);
            }
        }
        *list = out;
    }
}

/// The app `from` is `to` now.
pub fn app_merged(overview: &mut Value, from: &str, to: &str) {
    names(overview, RuleKind::App, "items", |n| same_name(n, from).then(|| to.to_string()));
}

/// After an import: an app that is another one here now goes by the name of that one.
pub fn apps_joined(overview: &mut Value, db: &Db) {
    names(overview, RuleKind::App, "items", |n| db.app_by_name(n).ok()?.map(|a| a.name).filter(|now| !same_name(now, n)));
}

/// The categories by id, to see afterwards which ones have another name.
#[derive(Debug, Default)]
pub struct CatNames([Vec<(i64, String)>; 2]);

impl CatNames {
    /// What cannot be read is as if nothing had changed.
    pub fn of(db: &Db) -> Self {
        let app = db.categories().map(|l| l.into_iter().map(|c| (c.id, c.name)).collect());
        let web = db.web_categories().map(|l| l.into_iter().map(|c| (c.id, c.name)).collect());
        Self([app.unwrap_or_default(), web.unwrap_or_default()])
    }
}

/// The cards go on counting the categories that were renamed.
pub fn categories_renamed(overview: &mut Value, before: &CatNames, now: &CatNames) {
    for (i, kind) in [RuleKind::App, RuleKind::Site].into_iter().enumerate() {
        let new = |id: i64| now.0[i].iter().find(|c| c.0 == id).map(|c| c.1.trim());
        let changed: Vec<(&str, &str)> =
            before.0[i].iter().filter_map(|(id, name)| Some((name.trim(), new(*id)?))).filter(|(old, new)| old != new).collect();
        if !changed.is_empty() {
            names(overview, kind, "cats", |n| changed.iter().find(|c| c.0 == n).map(|c| c.1.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn board() -> Value {
        json!({
            "l": [{ "id": "c1", "x": 0, "y": 0, "w": 96, "h": 96 }],
            "cards": {
                "c1": { "data": [{ "m": "app", "cats": ["Work", "", "Play"], "items": ["Code", "tg"] }, { "m": "web", "cats": ["Work"] }], "form": "line" },
                "c2": { "data": [{ "m": "apps", "items": ["TG", "Telegram"] }, { "m": "sites", "items": ["tg"] }, 5], "form": "something new" },
                "c3": null
            }
        })
    }

    #[test]
    fn names_follow() {
        let mut v = board();
        app_merged(&mut v, "tg", "Telegram");
        assert_eq!(v["cards"]["c1"]["data"][0]["items"], json!(["Code", "Telegram"]));
        assert_eq!(v["cards"]["c2"]["data"][0]["items"], json!(["Telegram"]), "once");
        assert_eq!(v["cards"]["c2"]["data"][1]["items"], json!(["tg"]), "a website");

        let names = |app: &[(i64, &str)], web: &[(i64, &str)]| CatNames([app, web].map(|l| l.iter().map(|c| (c.0, c.1.to_string())).collect()));
        let before = names(&[(1, "Work"), (2, "Play"), (3, "Gone")], &[(1, "Work")]);
        // two change places, one goes, the websites stay
        categories_renamed(&mut v, &before, &names(&[(1, "Play"), (2, "Work"), (4, "New")], &[(1, "Work")]));
        assert_eq!(v["cards"]["c1"]["data"][0]["cats"], json!(["Play", "", "Work"]));
        assert_eq!(v["cards"]["c1"]["data"][1]["cats"], json!(["Work"]));
        categories_renamed(&mut v, &before, &names(&[], &[(1, "Reading")]));
        assert_eq!(v["cards"]["c1"]["data"][0]["cats"], json!(["Play", "", "Work"]));
        assert_eq!(v["cards"]["c1"]["data"][1]["cats"], json!(["Reading"]));
        assert_eq!(v["l"], board()["l"]);
        assert_eq!(v["cards"]["c2"]["form"], "something new");
    }

    #[test]
    fn apps_that_an_import_joined() {
        let db = Db::open_in_memory().unwrap();
        let [tg, to] = ["tg", "Telegram"].map(|n| db.ensure_app(n, "", "", "").unwrap().id);
        let mut v = board();
        apps_joined(&mut v, &db);
        assert_eq!(v, board(), "nothing was joined, and Code is not known here");
        db.merge_apps(tg, to).unwrap();
        apps_joined(&mut v, &db);
        assert_eq!(v["cards"]["c1"]["data"][0]["items"], json!(["Code", "Telegram"]));
        assert_eq!(v["cards"]["c2"]["data"][0]["items"], json!(["Telegram"]));
        assert_eq!(v["cards"]["c2"]["data"][1]["items"], json!(["tg"]), "a website");
    }

    #[test]
    fn anything_can_be_in_the_file() {
        for v in [Value::Null, json!([]), json!("x"), json!({}), json!({ "cards": [] }), json!({ "cards": { "a": { "data": {} } } })] {
            let mut n = v.clone();
            app_merged(&mut n, "a", "b");
            categories_renamed(&mut n, &CatNames([vec![(1, "a".into())], vec![]]), &CatNames([vec![(1, "b".into())], vec![]]));
            assert_eq!(n, v);
        }
        assert_eq!((own_cards(&Value::Null), own_cards(&json!({})), own_cards(&board())), (None, Some(0), Some(3)));
    }
}
