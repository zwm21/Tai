//! Pictures of the user as category icons. They lie in `AppIcons` with a path relative to the data root, which 1.x reads
//! too. 1.x itself stores where the picked file was; [`adopt`] copies those pictures.

use crate::db::Db;
use crate::webserver::image_ext;
use anyhow::{Context, Result};
use std::hash::{Hash, Hasher};
use std::path::Path;

/// 1.x allows 1 MB.
const MAX: usize = 1024 * 1024;

/// Keep a picture and get its `IconFile`. The same picture gets the same file.
pub fn save(root: &Path, bytes: &[u8]) -> Result<String> {
    let ext = image_ext(bytes).filter(|_| bytes.len() <= MAX).context("not a picture that can be used")?;
    let mut h = std::hash::DefaultHasher::new();
    bytes.hash(&mut h);
    let name = format!("category-{:016x}.{ext}", h.finish());
    let dir = root.join("AppIcons");
    let file = dir.join(&name);
    if !file.exists() {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&file, bytes)?;
    }
    Ok(format!("AppIcons\\{name}"))
}

/// Copy the pictures of categories that still point to a file elsewhere on this computer (from 1.x). A file that is gone
/// or no picture stays as it is. Returns how many were copied.
pub fn adopt(db: &Db, root: &Path) -> Result<usize> {
    let mut n = 0;
    for table in ["CategoryModels", "WebSiteCategoryModels"] {
        let far: Vec<(i64, String)> = {
            let conn = db.conn();
            let mut st = conn.prepare(&format!("SELECT ID, IconFile FROM {table} WHERE IconFile LIKE '_:%' OR IconFile LIKE '/%'"))?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for (id, from) in far {
            let small = std::fs::metadata(&from).is_ok_and(|m| m.is_file() && m.len() <= MAX as u64);
            let Some(to) = small.then(|| std::fs::read(&from).ok()).flatten().and_then(|b| save(root, &b).ok()) else {
                log::debug!("{table} {id}: its picture cannot be read");
                continue;
            };
            db.conn().execute(&format!("UPDATE {table} SET IconFile = ?1 WHERE ID = ?2"), (&to, id))?;
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Category, WebCategory};

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];

    #[test]
    fn pictures() {
        let root = tempfile::tempdir().unwrap();
        let a = save(root.path(), PNG).unwrap();
        assert!(a.starts_with("AppIcons\\category-") && a.ends_with(".png"), "{a}");
        assert_eq!(save(root.path(), PNG).unwrap(), a);
        assert_eq!(std::fs::read(root.path().join(a.replace('\\', "/"))).unwrap(), PNG);
        assert!(save(root.path(), b"<html>").is_err());
        assert!(save(root.path(), &[PNG, &vec![0; MAX]].concat()).is_err());
    }

    #[test]
    fn from_1x() {
        let root = tempfile::tempdir().unwrap();
        let old = tempfile::tempdir().unwrap();
        let file = old.path().join("mine.jpg");
        std::fs::write(&file, [0xFF, 0xD8, 0xFF, 0xE0]).unwrap();
        let far = file.display().to_string();
        let gone = old.path().join("gone.png").display().to_string();
        let emoji = "pack://application:,,,/Tai;component/Resources/Emoji/(3).png";
        let db = Db::open_in_memory().unwrap();
        let app = |name: &str, icon: &str| db.save_category(&Category { name: name.into(), icon_file: icon.into(), ..Default::default() }, None, &[]).unwrap().id;
        let (a, b, c) = (app("a", &far), app("b", &gone), app("c", emoji));
        let w = db.save_web_category(&WebCategory { name: "w".into(), icon_file: far.clone(), ..Default::default() }, None, &[]).unwrap().id;
        assert_eq!(adopt(&db, root.path()).unwrap(), 2);
        let icon = |id| db.categories().unwrap().into_iter().find(|x| x.id == id).unwrap().icon_file;
        assert!(icon(a).starts_with("AppIcons\\category-") && icon(a).ends_with(".jpg"));
        assert_eq!((icon(b), icon(c)), (gone, emoji.to_string()));
        assert_eq!(db.web_categories().unwrap().into_iter().find(|x| x.id == w).unwrap().icon_file, icon(a));
        assert_eq!(adopt(&db, root.path()).unwrap(), 0);
    }
}
