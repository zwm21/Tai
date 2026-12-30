//! Tests of `icon_files.rs`.

use super::*;
use image::Rgba;

fn png(w: u32, h: u32, at: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    // Large on purpose.
    let enc = PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::NoFilter);
    let im = RgbaImage::from_fn(w, h, |x, y| Rgba(at(x, y)));
    enc.write_image(im.as_raw(), w, h, ExtendedColorType::Rgba8).unwrap();
    out
}

/// Not compressible.
fn noise(x: u32, y: u32) -> [u8; 4] {
    let n = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(2_654_435_761);
    [(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, 255]
}

fn read(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory(bytes).unwrap().into_rgba8()
}

fn id(p: &Path) -> u64 {
    let name = p.file_name().unwrap().to_string_lossy().into_owned();
    files(p.parent().unwrap()).unwrap().into_iter().find(|f| f.name == name).unwrap().id
}

#[test]
fn large_pictures_get_small() {
    let big = png(600, 300, noise);
    let small = smaller(&big).unwrap();
    assert!(small.len() < big.len());
    assert_eq!(read(&small).dimensions(), (128, 64));
    assert_eq!(smaller(&small), None, "small enough now");
    assert_eq!(smaller(&png(32, 32, noise)), None);
    // Not a picture, and one that ends in the middle.
    assert_eq!(smaller(&vec![7; 50_000]), None);
    assert_eq!(smaller(&big[..big.len() / 2]), None);
    // Nothing to see in it: the mask of an old icon was not read.
    assert_eq!(smaller(&png(300, 300, |x, y| { let p = noise(x, y); [p[0], p[1], p[2], 0] })), None);
}

#[test]
fn the_edge_of_a_logo_keeps_its_colour() {
    // Red on transparent black.
    let im = RgbaImage::from_fn(300, 300, |x, _| Rgba(if x < 101 { [255, 0, 0, 255] } else { [0, 0, 0, 0] }));
    let small = reduced(&im, 128);
    assert_eq!(small.dimensions(), (128, 128));
    assert!(small.pixels().all(|p| p.0[3] == 0 || p.0[..3] == [255, 0, 0]), "no dark edge");
    assert!(small.pixels().any(|p| p.0[3] > 0 && p.0[3] < 255), "a soft one");
    assert_eq!(small.get_pixel(0, 0).0, [255, 0, 0, 255]);
    // A thin one does not vanish.
    assert_eq!(reduced(&RgbaImage::new(2000, 3), 128).dimensions(), (128, 1));
}

/// An icon file with one picture of 32 bits, whose mask hides everything.
fn ico_32(side: u32, at: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let mask = (side.div_ceil(32) * 4 * side) as usize;
    let len = 40 + side * side * 4 + mask as u32;
    let mut b = vec![0, 0, 1, 0, 1, 0, side as u8, side as u8, 0, 0, 1, 0, 32, 0];
    b.extend(len.to_le_bytes());
    b.extend(22u32.to_le_bytes());
    b.extend(40u32.to_le_bytes());
    b.extend(side.to_le_bytes());
    b.extend((side * 2).to_le_bytes());
    b.extend([1, 0, 32, 0]);
    b.extend([0; 24]);
    for y in (0..side).rev() {
        for x in 0..side {
            let [r, g, bl, a] = at(x, y);
            b.extend([bl, g, r, a]);
        }
    }
    b.extend(vec![0xFF; mask]);
    b
}

#[test]
fn an_icon_file_is_read_like_a_browser_does() {
    let at = |x: u32, y: u32| { let p = noise(x, y); [p[0], p[1], p[2], if x < 8 { 90 } else { 255 }] };
    let small = read(&smaller(&ico_32(80, at)).unwrap());
    assert_eq!(small.dimensions(), (80, 80));
    assert!(small.enumerate_pixels().all(|(x, y, p)| p.0 == at(x, y)), "its own transparency counts, not the mask");
    // No transparency of its own: only the mask says what is seen.
    assert_eq!(smaller(&ico_32(80, |x, y| { let p = noise(x, y); [p[0], p[1], p[2], 0] })), None);
    let whole = ico_32(80, at);
    for n in [30, 70, 20_000] {
        assert_eq!(smaller(&whole[..n]), None);
    }
}

#[test]
fn a_jpeg_without_its_end_stays() {
    let mut jpg = Vec::new();
    let im = image::RgbImage::from_fn(400, 400, |x, y| { let p = noise(x, y); image::Rgb([p[0], p[1], p[2]]) });
    im.write_to(&mut Cursor::new(&mut jpg), ImageFormat::Jpeg).unwrap();
    assert!(smaller(&jpg).is_some());
    assert_eq!(smaller(&jpg[..jpg.len() - 2]), None);
}

#[test]
fn a_jpeg_for_printing_stays() {
    let of = |im: image::DynamicImage| {
        let mut jpg = Vec::new();
        im.write_to(&mut Cursor::new(&mut jpg), ImageFormat::Jpeg).unwrap();
        jpg
    };
    let im = image::DynamicImage::from(image::RgbImage::from_fn(400, 400, |x, y| { let p = noise(x, y); image::Rgb([p[0], p[1], p[2]]) }));
    let grey = of(im.to_luma8().into());
    let mut jpg = of(im);
    assert_eq!((jpeg_colours(&grey), jpeg_colours(&jpg)), (Some(1), Some(3)));
    assert!(smaller(&grey).is_some() && smaller(&jpg).is_some());
    let at = jpg.windows(2).position(|w| w[0] == 0xFF && (0xC0..=0xC2).contains(&w[1])).unwrap();
    jpg[at + 9] = 4;
    assert_eq!(jpeg_colours(&jpg), Some(4));
    assert_eq!(smaller(&jpg), None);
}

/// A part that says it has 4 GB.
#[test]
fn a_boundless_webp_is_left_alone() {
    let mut webp = Vec::new();
    RgbaImage::from_fn(200, 200, |x, y| Rgba(noise(x, y))).write_to(&mut Cursor::new(&mut webp), ImageFormat::WebP).unwrap();
    assert!(is_whole_webp(&webp) && smaller(&webp).is_some());
    webp.extend(b"EXIF\xF0\xFF\xFF\xFF");
    assert!(!is_whole_webp(&webp));
    assert_eq!(smaller(&webp), None);
    assert!(is_whole_webp(b"RIFF\x04\0\0\0WEBP"));
}

#[test]
fn only_text_is_no_picture_for_sure() {
    for yes in [&b""[..], b"<!DOCTYPE html>", b"\n\t<svg xmlns=", "\u{feff}<html>".as_bytes(), b"Not Found"] {
        assert!(is_text(yes), "{yes:?}");
    }
    // A cursor file, and an AVIF that calls itself something else.
    for no in [&b"\0\0\x02\0\x01\0"[..], b"\0\0\0\x20ftypmif1"] {
        assert!(!is_text(no) && image_ext(no).is_none());
    }
}

#[test]
fn a_moving_picture_stays() {
    let mut gif = Vec::new();
    {
        let mut e = image::codecs::gif::GifEncoder::new(&mut gif);
        for i in 0..2 {
            e.encode_frame(image::Frame::new(RgbaImage::from_fn(200, 200, |x, y| Rgba(noise(x + i, y))))).unwrap();
        }
    }
    assert!(gif.len() > BIG);
    assert_eq!(smaller(&gif), None);
}

/// A picture that says it is 65535 pixels wide and high: 17 GB.
#[test]
fn a_boundless_gif_is_left_alone() {
    let mut gif = b"GIF89a\xFF\xFF\xFF\xFF\x80\0\0\0\0\0\xFF\xFF\xFF".to_vec();
    gif.extend(b"\x2C\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0\x3B");
    gif.resize(BIG + 100, 0);
    assert_eq!(smaller(&gif), None);
}

/// Left by a Tai that ended between the two steps of `link`: another name of the picture of last month.
#[test]
fn a_leftover_is_not_written_into() {
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (dir.path().join("Site202611.ico"), dir.path().join("Site202612.ico"));
    let (a, b) = (png(20, 20, noise), png(21, 21, noise));
    std::fs::write(&old, &a).unwrap();
    std::fs::hard_link(&old, part_of(&new)).unwrap();
    save(&new, &b).unwrap();
    assert_eq!((std::fs::read(&old).unwrap(), std::fs::read(&new).unwrap()), (a, b));
    assert!(!part_of(&new).exists());
}

#[test]
fn a_new_month_shares_the_picture() {
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (dir.path().join("Site202612.ico"), dir.path().join("Site202701.ico"));
    let icon = png(300, 300, noise);
    save(&old, &icon).unwrap();
    save(&new, &icon).unwrap();
    assert_eq!(std::fs::read(&old).unwrap(), std::fs::read(&new).unwrap());
    if cfg!(windows) {
        assert_eq!(id(&old), id(&new));
    }
    // Another picture under the name of one of them leaves the other alone.
    let other = png(20, 20, noise);
    let before = std::fs::read(&old).unwrap();
    save(&new, &other).unwrap();
    assert_eq!((std::fs::read(&old).unwrap(), std::fs::read(&new).unwrap()), (before, other));
    assert_eq!(files(dir.path()).unwrap().len(), 2, "nothing left behind");
}

#[test]
fn months_before() {
    let v = earlier(Path::new("a/Site202702.ico"));
    let names: Vec<_> = v.iter().map(|p| p.file_name().unwrap().to_str().unwrap()).collect();
    assert_eq!((names.len(), names[0], names[1], names[11]), (12, "Site202701.ico", "Site202612.ico", "Site202602.ico"));
    assert!(earlier(Path::new("a/Site.ico")).is_empty());
    assert_eq!(stamp("Linux202609"), Some(("Linux", "202609")));
    assert_eq!((stamp("202609"), stamp("Linux"), stamp("äöü")), (None, None, None));
}

#[test]
fn cleaning() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join(DIR);
    std::fs::create_dir_all(&dir).unwrap();
    let put = |name: &str, bytes: &[u8]| std::fs::write(dir.join(name), bytes).unwrap();
    let (icon, other, big) = (png(16, 16, noise), png(17, 17, noise), png(500, 500, noise));
    let month = chrono::Local::now().format("%Y%m").to_string();
    put("A202601.ico", &icon); // named by a page
    put("A202602.ico", &other); // by nobody
    put("A202603.ico", &icon); // by nobody, the newest
    put("B202601.ico", &big); // by a website, the way 1.x writes it
    put("B202602.ico", &big); // by an undo
    put("B202603.ico", b"<svg></svg>"); // no picture
    put("C202601.ico", &other); // by nobody, the only one
    put(&format!("D{month}.ico"), &icon); // just loaded
    put("D299901.ico", &icon);
    put("E202601.ico", b"");
    put("host.none", b"202612");
    put("F202601.ico.part", b"half");
    let db = Db::open_in_memory().unwrap();
    db.conn()
        .execute_batch(
            r#"INSERT INTO WebUrlModels (Url, IconFile) VALUES ('https://a.example/', 'WebFavicons\A202601.ico'), ('https://b.example/', '');
               INSERT INTO WebSiteModels (Domain, IconFile) VALUES ('b.example', 'D:\Old Tai\WebFavicons\B202601.ico');
               INSERT INTO SortUndoModels (BatchID, What, Data) VALUES (1, 'look', '{"old":{"icon":"WebFavicons\\B202602.ico"},"new":{}}');"#,
        )
        .unwrap();
    let done = clean(&db, root.path()).unwrap();
    let mut left: Vec<String> = files(&dir).unwrap().into_iter().map(|f| f.name).collect();
    left.sort();
    let mut want: Vec<String> = ["A202601.ico", "A202603.ico", "B202601.ico", "B202602.ico", "C202601.ico", "D299901.ico", "host.none"].map(String::from).into();
    want.push(format!("D{month}.ico"));
    want.sort();
    assert_eq!(left, want);
    assert_eq!((done.removed, done.shrunk), (3, 2));
    assert_eq!(read(&std::fs::read(dir.join("B202601.ico")).unwrap()).dimensions(), (128, 128));
    assert_eq!(std::fs::read(dir.join("A202601.ico")).unwrap(), icon);
    if cfg!(windows) {
        assert_eq!(done.linked, 4, "A, A, D, D are one file, B and B another");
        assert_eq!(id(&dir.join("A202601.ico")), id(&dir.join("D299901.ico")));
        assert_eq!(id(&dir.join("B202601.ico")), id(&dir.join("B202602.ico")));
    }
    // Nothing is left to do.
    assert_eq!(clean(&db, root.path()).unwrap(), Tidied::default());
    assert_eq!(clean(&db, &root.path().join("none")).unwrap(), Tidied::default());
}
