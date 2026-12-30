//! The files in `WebFavicons`: one for every website and month (`<site><yyyyMM>.ico`), the way 1.x names them. A new one is
//! kept no larger than it is shown and shares its place on the disk with the same picture of an earlier month; [`clean`]
//! does that to all that are there. The names stay, so the database, its backups and 1.x find them as before.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::Result;
use image::codecs::gif::GifDecoder;
use image::codecs::png::{CompressionType, FilterType, PngDecoder, PngEncoder};
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ColorType, DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits, RgbaImage};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};

use crate::db::Db;
use crate::storage::{files, DirFile};
use crate::webserver::image_ext;

pub const DIR: &str = "WebFavicons";
/// The largest a website icon is shown is 40 px, at 300 % that is 120.
const PX: u32 = 128;
/// Files up to this size stay as they are.
const BIG: usize = 16 * 1024;

/// `Linux202609` → (`Linux`, `202609`): a name followed by year and month.
pub fn stamp(stem: &str) -> Option<(&str, &str)> {
    let n = stem.len();
    if n <= 6 || !stem.is_char_boundary(n - 6) {
        return None;
    }
    let (base, tail) = stem.split_at(n - 6);
    tail.bytes().all(|b| b.is_ascii_digit()).then_some((base, tail))
}

/// The same picture with fewer bytes. None: it is small, moves, is not complete, or cannot be read.
fn smaller(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() <= BIG {
        return None;
    }
    // Pictures come from anywhere: a decoder that gives up in the middle must not end more than this one.
    std::panic::catch_unwind(|| redrawn(bytes)).ok().flatten().filter(|b| b.len() < bytes.len())
}

/// A picture can say that it is as large as it likes, and memory that is not there ends the program.
fn limits() -> Limits {
    let mut l = Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(8192), Some(8192), Some(300 << 20));
    l
}

fn redrawn(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format()?;
    // Everybody shows a JPEG that ends too early in another way.
    let is_cut = format == ImageFormat::Jpeg && !bytes[bytes.len().saturating_sub(1024)..].windows(2).any(|w| w == [0xFF, 0xD9]);
    // One in the colours of printing is shown with the help of its profile, which is not read here.
    let is_print = format == ImageFormat::Jpeg && !matches!(jpeg_colours(bytes), Some(1 | 3));
    if is_cut || is_print || format == ImageFormat::WebP && !is_whole_webp(bytes) || moves(bytes, format) {
        return None;
    }
    if format == ImageFormat::Ico {
        return packed(&reduced(&ico(bytes)?, PX), None);
    }
    reader.limits(limits());
    let mut d = reader.into_decoder().ok()?;
    // The picture, and the copy of it with 8 bits for each colour.
    let (w, h) = d.dimensions();
    limits().reserve(d.total_bytes().saturating_add(u64::from(w) * u64::from(h) * 4)).ok()?;
    let is_rgb = matches!(d.color_type(), ColorType::Rgb8 | ColorType::Rgba8 | ColorType::Rgb16 | ColorType::Rgba16);
    let profile = if is_rgb { d.icc_profile().ok().flatten() } else { None };
    let turn = d.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(d).ok()?;
    picture.apply_orientation(turn);
    packed(&reduced(&picture.into_rgba8(), PX), profile)
}

fn packed(small: &RgbaImage, profile: Option<Vec<u8>>) -> Option<Vec<u8>> {
    if small.pixels().all(|p| p.0[3] == 0) {
        return None;
    }
    let mut out = Vec::new();
    let mut png = PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive);
    if let Some(p) = profile {
        png.set_icc_profile(p).ok()?;
    }
    png.write_image(small.as_raw(), small.width(), small.height(), ExtendedColorType::Rgba8).ok()?;
    Some(out)
}

/// The largest picture in an icon file, the one a browser takes. Only the two kinds that are read the same everywhere: PNG,
/// and 32 bits with a transparency of their own, where the mask beside them does not count.
fn ico(bytes: &[u8]) -> Option<RgbaImage> {
    let short = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let side = |at: usize| Some(match *bytes.get(at)? { 0 => 256, n => u32::from(n) });
    let entry = |i: usize| {
        let at = 6 + 16 * i;
        Some((side(at)? * side(at + 1)?, short(at + 6)?, long(at + 8)? as usize, long(at + 12)? as usize))
    };
    let all: Vec<_> = (0..short(4)? as usize).map(entry).collect::<Option<_>>()?;
    let &(_, bits, len, from) = all.iter().max_by_key(|e| (e.0, e.1))?;
    let one = bytes.get(from..from.checked_add(len)?)?;
    if one.starts_with(b"\x89PNG") {
        let mut r = ImageReader::with_format(Cursor::new(one), ImageFormat::Png);
        r.limits(limits());
        return Some(r.decode().ok()?.into_rgba8());
    }
    // The height counts the mask too.
    let (head, w, h) = (long(from)? as usize, long(from + 4)?, long(from + 8)? / 2);
    if bits != 32 || short(from + 14)? != 32 || long(from + 16)? != 0 || w == 0 || h == 0 || w.max(h) > 1024 {
        return None;
    }
    let px = one.get(head..head.checked_add(w as usize * h as usize * 4)?)?;
    let im = RgbaImage::from_fn(w, h, |x, y| {
        let at = ((h - 1 - y) as usize * w as usize + x as usize) * 4;
        image::Rgba([px[at + 2], px[at + 1], px[at], px[at + 3]])
    });
    im.pixels().any(|p| p.0[3] > 0).then_some(im)
}

/// How many colours a pixel of a JPEG has: 1 = grey, 3, 4 = those of printing.
fn jpeg_colours(bytes: &[u8]) -> Option<u8> {
    let mut at = 2;
    loop {
        match (*bytes.get(at)?, *bytes.get(at + 1)?) {
            (0xFF, 0xFF) => at += 1,
            (0xFF, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) => return bytes.get(at + 9).copied(),
            (0xFF, _) => at += 2 + u16::from_be_bytes([*bytes.get(at + 2)?, *bytes.get(at + 3)?]) as usize,
            _ => return None,
        }
    }
}

/// Every part of the file ends in it. The decoder believes the length that is written there, and asks for that much memory.
fn is_whole_webp(bytes: &[u8]) -> bool {
    let mut at = 12;
    while let Some(len) = bytes.get(at + 4..at + 8) {
        let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize;
        if len > bytes.len() - at - 8 {
            return false;
        }
        at += 8 + len + len % 2;
    }
    true
}

fn moves(bytes: &[u8], format: ImageFormat) -> bool {
    let c = Cursor::new(bytes);
    match format {
        ImageFormat::Gif => GifDecoder::new(c).is_ok_and(|mut d| d.set_limits(limits()).is_err() || d.into_frames().take(2).count() > 1),
        ImageFormat::Png => PngDecoder::with_limits(c, limits()).and_then(|d| d.is_apng()).unwrap_or(false),
        ImageFormat::WebP => WebPDecoder::new(c).is_ok_and(|d| d.has_animation()),
        _ => false,
    }
}

/// At most `max` pixels wide and high. Every pixel is the mean of those it covers, weighted by how opaque they are: the
/// colour of a transparent one means nothing.
fn reduced(from: &RgbaImage, max: u32) -> RgbaImage {
    let (w, h) = from.dimensions();
    let longer = w.max(h);
    if longer <= max {
        return from.clone();
    }
    let to = |n: u32| ((u64::from(n) * u64::from(max) + u64::from(longer) / 2) / u64::from(longer)).max(1) as u32;
    let (nw, nh) = (to(w), to(h));
    // For every new column or row: the old ones it covers, and how much of each.
    let cover = |new: u32, old: u32| -> Vec<Vec<(u32, f64)>> {
        let step = f64::from(old) / f64::from(new);
        let one = |i: u32| {
            let (a, b) = (f64::from(i) * step, f64::from(i + 1) * step);
            let part = |s: u32| (s, b.min(f64::from(s + 1)) - a.max(f64::from(s)));
            (a as u32..(b.ceil() as u32).min(old)).map(part).filter(|p| p.1 > 1e-9).collect()
        };
        (0..new).map(one).collect()
    };
    let (columns, rows) = (cover(nw, w), cover(nh, h));
    RgbaImage::from_fn(nw, nh, |x, y| {
        let (mut sum, mut opaque, mut area) = ([0.0; 3], 0.0, 0.0);
        for (sy, wy) in &rows[y as usize] {
            for (sx, wx) in &columns[x as usize] {
                let p = from.get_pixel(*sx, *sy).0;
                let part = wx * wy;
                let a = part * f64::from(p[3]);
                area += part;
                opaque += a;
                for (s, c) in sum.iter_mut().zip(p) {
                    *s += a * f64::from(c);
                }
            }
        }
        let c = |i: usize| if opaque > 0.0 { (sum[i] / opaque).round() as u8 } else { 0 };
        image::Rgba([c(0), c(1), c(2), (opaque / area).round() as u8])
    })
}

fn part_of(file: &Path) -> PathBuf {
    let mut p = file.as_os_str().to_owned();
    p.push(".part");
    p.into()
}

/// Held while a file is made under its temporary name: two websites can have the same name (`a.com` and `a.net`).
static MAKING: Mutex<()> = Mutex::new(());

/// Under its name only when it is complete and on the disk. A file that shares its place with others is not written into,
/// also not one that was left under the temporary name.
fn replace(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let _one = MAKING.lock();
    let part = part_of(file);
    let _ = std::fs::remove_file(&part);
    let write = || {
        let mut f = std::fs::File::create_new(&part)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&part, file)
    };
    write().inspect_err(|_| drop(std::fs::remove_file(&part)))
}

/// Let `file` be another name of `same`. An error where the disk cannot do that, or after 1024 names (NTFS).
fn link(same: &Path, file: &Path) -> std::io::Result<()> {
    let _one = MAKING.lock();
    let part = part_of(file);
    let _ = std::fs::remove_file(&part);
    std::fs::hard_link(same, &part)?;
    std::fs::rename(&part, file).inspect_err(|_| drop(std::fs::remove_file(&part)))
}

/// Store the icon of a website for this month.
pub(crate) fn save(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let bytes = smaller(bytes).map_or(Cow::Borrowed(bytes), Cow::Owned);
    let same = |p: &PathBuf| std::fs::metadata(p).is_ok_and(|m| m.len() == bytes.len() as u64) && std::fs::read(p).is_ok_and(|b| b == *bytes);
    match earlier(file).into_iter().find(same) {
        Some(old) if link(&old, file).is_ok() => Ok(()),
        _ => replace(file, &bytes),
    }
}

/// The files of the year before `file`, last month first.
fn earlier(file: &Path) -> Vec<PathBuf> {
    let name = |f: &Path| Some((f.file_stem()?.to_str()?.to_string(), f.extension()?.to_str()?.to_string()));
    let Some((stem, ext)) = name(file) else { return vec![] };
    let Some((base, at)) = stamp(&stem) else { return vec![] };
    let at: u32 = at.parse().unwrap_or(0);
    let months = (at / 100 * 12 + at % 100).saturating_sub(1);
    (1..=12).filter_map(|n| months.checked_sub(n)).map(|m| file.with_file_name(format!("{base}{:04}{:02}.{ext}", m / 12, m % 12 + 1))).collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tidied {
    pub removed: usize,
    pub shrunk: usize,
    pub linked: usize,
}

/// `f` of every item, on a few threads: thousands of small files, and opening one takes longer than reading it.
fn each<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, f) = (&AtomicUsize::new(0), &f);
    let work = move || {
        let mut done = Vec::new();
        while let Some(x) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
            done.push(f(x));
        }
        done
    };
    let n = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    std::thread::scope(|s| {
        let all: Vec<_> = (0..n).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

/// Files by their content.
fn by_content(files: &[PathBuf]) -> HashMap<[u8; 32], Vec<PathBuf>> {
    let hash = |p: &PathBuf| std::fs::read(p).ok().map(|b| (Sha256::digest(b).into(), p.clone()));
    let mut out: HashMap<_, Vec<_>> = HashMap::new();
    for (h, p) in each(files, hash).into_iter().flatten() {
        out.entry(h).or_default().push(p);
    }
    out
}

/// The first bytes of a page, a message or nothing at all. What is neither that nor a kind of picture that is known here can
/// still be one that is shown.
fn is_text(head: &[u8]) -> bool {
    head.iter().all(|b| *b >= b' ' || matches!(b, b'\t' | b'\n' | b'\r'))
}

/// Remove what is no picture and what nothing names any more, make the large ones smaller, and keep every picture once.
/// The newest icon of a website always stays: a backup of the database can name one of any month, and gets that instead.
pub fn clean(db: &Db, root: &Path) -> Result<Tidied> {
    let dir = root.join(DIR);
    let mut done = Tidied::default();
    if !dir.is_dir() {
        return Ok(done);
    }
    let named = db.icon_names()?;
    let this_month = chrono::Local::now().format("%Y%m").to_string();
    let mut sites: HashMap<String, Vec<(String, PathBuf)>> = HashMap::new();
    let mut remove = |p: &Path| match std::fs::remove_file(p) {
        Ok(()) => done.removed += 1,
        Err(e) => log::debug!("icon not removed: {e}"),
    };
    {
        let _one = MAKING.lock();
        for f in files(&dir)?.iter().filter(|f| f.name.to_lowercase().ends_with(".ico.part")) {
            let _ = std::fs::remove_file(&f.path);
        }
    }
    let is_picture = |f: &DirFile| {
        let stem = f.name.to_lowercase().strip_suffix(".ico")?.to_string();
        let mut head = Vec::new();
        match std::fs::File::open(&f.path).and_then(|h| h.take(16).read_to_end(&mut head)) {
            Ok(_) => Some((stem, f.path.clone(), image_ext(&head).is_some() || !is_text(&head))),
            Err(e) => {
                log::debug!("icon not read: {e}");
                None
            }
        }
    };
    for (stem, path, yes) in each(&files(&dir)?, is_picture).into_iter().flatten() {
        if yes {
            let (site, month) = stamp(&stem).unwrap_or((&stem, ""));
            sites.entry(site.to_string()).or_default().push((month.to_string(), path));
        } else {
            remove(&path);
        }
    }
    let mut stay = Vec::new();
    for mut all in sites.into_values() {
        all.sort();
        let newest = all.pop();
        for (month, p) in all {
            // One of this month can be there already without a name in the database.
            let is_named = p.file_name().is_some_and(|n| named.contains(&n.to_string_lossy().to_lowercase()));
            if is_named || month == this_month {
                stay.push(p);
            } else {
                remove(&p);
            }
        }
        stay.extend(newest.map(|n| n.1));
    }

    stay.retain(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > BIG as u64));
    let same: Vec<_> = by_content(&stay).into_values().collect();
    let shrink = |same: &Vec<PathBuf>| {
        let Some(small) = std::fs::read(&same[0]).ok().and_then(|b| smaller(&b)) else { return 0 };
        let ok = |p: &&PathBuf| replace(p, &small).inspect_err(|e| log::debug!("icon not replaced: {e}")).is_ok();
        same.iter().filter(ok).count()
    };
    done.shrunk = each(&same, shrink).into_iter().sum();
    done.linked = share(&dir)?;
    Ok(done)
}

/// Keep files with the same content once. Returns how many were copies.
fn share(dir: &Path) -> Result<usize> {
    let mut sizes: HashMap<u64, Vec<_>> = HashMap::new();
    let mut ids = HashMap::new();
    for f in files(dir)?.into_iter().filter(|f| f.bytes > 0 && f.name.to_lowercase().ends_with(".ico")) {
        ids.insert(f.path.clone(), f.id);
        sizes.entry(f.bytes).or_default().push(f.path);
    }
    let alike: Vec<PathBuf> = sizes.into_values().filter(|v| v.len() > 1).flatten().collect();
    let same: Vec<_> = by_content(&alike).into_values().filter(|v| v.len() > 1).collect();
    let one = |same: &Vec<PathBuf>| {
        let (mut kept, mut n): (Vec<(&PathBuf, u64)>, _) = (Vec::new(), 0);
        for p in same {
            let id = ids[p];
            if id != 0 && kept.iter().any(|k| k.1 == id) {
                continue;
            }
            if kept.last().is_some_and(|k| link(k.0, p).is_ok()) {
                n += 1;
            } else {
                kept.push((p, id));
            }
        }
        n
    };
    Ok(each(&same, one).into_iter().sum())
}

impl Db {
    /// The files in `WebFavicons` that something in the database names, in lower case and without the folder.
    fn icon_names(&self) -> Result<HashSet<String>> {
        // 1.x writes whole paths, on Windows.
        let name = |s: &str| {
            let s = s.replace('\\', "/").to_lowercase();
            s.contains("webfavicons/").then(|| s.rsplit('/').next().unwrap_or_default().to_string())
        };
        let c = self.conn();
        let mut out = HashSet::new();
        for t in ["WebSiteModels", "WebUrlModels", "WebSiteCategoryModels", "CategoryModels", "SortCategoryModels"] {
            let mut s = c.prepare(&format!("SELECT DISTINCT IconFile FROM {t} WHERE IconFile<>''"))?;
            let mut rows = s.query([])?;
            while let Some(r) = rows.next()? {
                out.extend(name(r.get_ref(0)?.as_str().unwrap_or_default()));
            }
        }
        // What an undo brings back: JSON with the looks of categories.
        fn texts(v: &serde_json::Value, f: &mut impl FnMut(&str)) {
            match v {
                serde_json::Value::String(s) => f(s),
                serde_json::Value::Array(a) => a.iter().for_each(|v| texts(v, f)),
                serde_json::Value::Object(o) => o.values().for_each(|v| texts(v, f)),
                _ => {}
            }
        }
        let mut s = c.prepare("SELECT Data FROM SortUndoModels WHERE Data LIKE '%WebFavicons%'")?;
        for data in s.query_map([], |r| r.get::<_, String>(0))? {
            if let Ok(v) = serde_json::from_str(&data?) {
                texts(&v, &mut |s| out.extend(name(s)));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "icon_files_tests.rs"]
mod tests;
