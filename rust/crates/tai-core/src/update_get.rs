//! Getting a new version: download the file of a release, check it, and for a portable copy put the new program in place.
//! Only after a click on 下载并更新. The setup of an installed Tai replaces the program itself.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::backup::patient;
use crate::update::{Asset, Source};

/// In the folder of [`tmp_dir`]: the new setup makes this empty file as soon as it runs. Tai closes only then.
pub const SETUP_STARTED: &str = "setup-started";
/// Breaks in a row after which a download is given up.
const TRIES: u32 = 5;
/// A break counts as a new one when at least this much came before it.
const STEP: u64 = 64 << 10;

#[derive(Debug, thiserror::Error)]
pub enum GetError {
    #[error("stopped by the user")]
    Cancelled,
    #[error("not enough free space, {need} bytes needed")]
    DiskFull { need: u64 },
    #[error("not the published file")]
    Damaged,
    #[error("{0}")]
    Net(String),
    #[error("{0}")]
    File(#[from] io::Error),
}

/// `Data/update-tmp`: on the drive of the program, so the new one can be moved into its place.
pub fn tmp_dir(root: &Path) -> PathBuf {
    root.join("Data").join("update-tmp")
}

/// Remove what an update left behind.
pub fn clean_tmp(root: &Path) {
    match fs::remove_dir_all(tmp_dir(root)) {
        // The setup that has started this Tai may still run.
        Err(e) if e.kind() != io::ErrorKind::NotFound => log::info!("files of an update: {e}"),
        _ => {}
    }
}

/// Room for the file, what the setup unpacks, and the new program beside the old one. `exe`: size of the program.
pub fn check_space(root: &Path, file: u64, exe: u64) -> Result<(), GetError> {
    let need = file + 3 * exe + (32 << 20);
    let full = |dir: &Path| crate::backup::free_bytes(dir).is_some_and(|free| free < need);
    if full(&root.join("Data")) || full(&std::env::temp_dir()) {
        return Err(GetError::DiskFull { need });
    }
    Ok(())
}

/// Download `asset` into the folder `dir` and check it. `progress` gets the bytes that are there.
pub fn download(source: &Source, asset: &Asset, dir: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<PathBuf, GetError> {
    fs::create_dir_all(dir)?;
    let done = dir.join(&asset.name);
    // A setup that has failed still runs while it shows why. Windows lets nobody replace it then, but it can be started again.
    if File::open(&done).and_then(|mut f| is_asset(&mut f, asset)).unwrap_or(false) {
        progress(asset.size);
        return Ok(done);
    }
    let part = dir.join(format!("{}.part", asset.name));
    // No limit for the whole: a slow line may take its time as long as something comes.
    let agents = source.agents(|b| b.timeout_connect(Some(Duration::from_secs(10))).timeout_per_read(Some(source.read)));
    for _ in 0..2 {
        match fetch(source, &agents, asset, &part, cancel, progress) {
            Ok(()) if is_asset(&mut patient(|| File::open(&part))?, asset)? => {
                patient(|| fs::rename(&part, &done))?;
                return Ok(done);
            }
            Ok(()) | Err(GetError::Damaged) => log::warn!("update: the downloaded file is not the published one"),
            Err(e) => return Err(e),
        }
    }
    let _ = fs::remove_file(&part);
    Err(GetError::Damaged)
}

/// Why a piece of a download ended before the file was complete.
enum Break {
    Again(String),
    Stop(GetError),
}

fn fetch(source: &Source, agents: &[ureq::Agent], asset: &Asset, part: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<(), GetError> {
    let mut file = File::create(part)?;
    let (mut have, mut best, mut way, mut breaks) = (0, 0, 0, 0);
    loop {
        let why = match piece(&agents[way % agents.len()], asset, &mut file, &mut have, cancel, progress) {
            Ok(()) if have == asset.size => {
                file.sync_all()?;
                return Ok(());
            }
            Ok(()) => "the connection ended early".to_string(),
            Err(Break::Again(why)) => why,
            Err(Break::Stop(e)) => return Err(e),
        };
        if have >= best + STEP {
            // This way works, it only breaks off.
            (best, breaks) = (have, 0);
        } else {
            way += 1;
        }
        breaks += 1;
        log::info!("update: {why} at {have} of {} bytes, break {breaks}", asset.size);
        if breaks >= TRIES {
            return Err(GetError::Net(why));
        }
        pause(source.pause * breaks, cancel)?;
    }
}

fn pause(time: Duration, cancel: &AtomicBool) -> Result<(), GetError> {
    let step = Duration::from_millis(50);
    for _ in 0..time.as_millis().div_ceil(step.as_millis()) {
        if cancel.load(Ordering::Relaxed) {
            return Err(GetError::Cancelled);
        }
        std::thread::sleep(step);
    }
    Ok(())
}

/// One request: the rest of the file from `have` on, as far as it comes.
fn piece(agent: &ureq::Agent, asset: &Asset, file: &mut File, have: &mut u64, cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<(), Break> {
    let net = |e: String| Break::Again(crate::diag::scrub_urls(&e));
    let disk = |e: io::Error| {
        Break::Stop(match e.kind() {
            io::ErrorKind::StorageFull => GetError::DiskFull { need: asset.size },
            _ => GetError::File(e),
        })
    };
    let start_over = |have: &mut u64, file: &mut File| {
        *have = 0;
        file.set_len(0).and_then(|()| file.rewind()).map_err(disk)
    };
    if cancel.load(Ordering::Relaxed) {
        return Err(Break::Stop(GetError::Cancelled));
    }

    let mut req = agent.get(&asset.url).header("Accept-Encoding", "identity");
    if *have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(416)) => {
            start_over(have, file)?;
            return Err(net("no such range".into()));
        }
        // Asking again would not change it.
        Err(ureq::Error::StatusCode(c)) if (400..500).contains(&c) && c != 408 && c != 429 => {
            return Err(Break::Stop(GetError::Net(format!("http status {c}"))));
        }
        Err(e) => return Err(net(e.to_string())),
    };
    let from = resp.headers().get("content-range").and_then(|v| v.to_str().ok()).and_then(range_start);
    match resp.status().as_u16() {
        // The whole file, also when only the rest was asked for.
        200 if *have > 0 => start_over(have, file)?,
        200 => {}
        206 if *have > 0 && from == Some(*have) => {}
        s => {
            start_over(have, file)?;
            return Err(net(format!("http status {s} with another range")));
        }
    }

    let mut body = resp.into_body().into_reader();
    let mut buf = vec![0; 64 << 10];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Break::Stop(GetError::Cancelled));
        }
        let n = body.read(&mut buf).map_err(|e| net(e.to_string()))?;
        if n == 0 {
            return Ok(());
        }
        if *have + n as u64 > asset.size {
            return Err(Break::Stop(GetError::Damaged));
        }
        file.write_all(&buf[..n]).map_err(disk)?;
        *have += n as u64;
        progress(*have);
    }
}

/// `bytes 100-199/200` → 100.
fn range_start(v: &str) -> Option<u64> {
    v.strip_prefix("bytes ")?.split('-').next()?.parse().ok()
}

fn is_asset(file: &mut File, asset: &Asset) -> io::Result<bool> {
    if file.metadata()?.len() != asset.size {
        return Ok(false);
    }
    let mut hash = Sha256::new();
    let mut buf = vec![0; 64 << 10];
    loop {
        match file.read(&mut buf)? {
            0 => break,
            n => hash.update(&buf[..n]),
        }
    }
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok(hex == asset.sha256)
}

/// Check a downloaded file once more, right before it is used. While the handle is open nobody can change the file.
pub fn hold(path: &Path, asset: &Asset) -> Result<File, GetError> {
    let mut open = OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        open.share_mode(windows::Win32::Storage::FileSystem::FILE_SHARE_READ.0);
    }
    let mut file = patient(|| open.open(path))?;
    if !is_asset(&mut file, asset)? {
        return Err(GetError::Damaged);
    }
    Ok(file)
}

// ------------------------------------------------------------------ how this Tai was installed

/// Scoop keeps its own two files beside the program (older versions call them `install.json`, `manifest.json`).
pub fn is_scoop(dir: &Path) -> bool {
    [["scoop-install.json", "scoop-manifest.json"], ["install.json", "manifest.json"]].iter().any(|two| two.iter().all(|f| dir.join(f).is_file()))
}

/// Whether the setup of `product` has installed the program in `dir`, for this user. Not true for a copy of it.
pub fn is_installed(product: &str, dir: &Path) -> bool {
    #[cfg(windows)]
    {
        let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{product}");
        let at = crate::autostart::user_text(&key, "UninstallString");
        at.is_some_and(|s| Path::new(s.trim().trim_matches('"')).parent().is_some_and(|p| crate::legacy::path_key(p) == crate::legacy::path_key(dir)))
    }
    #[cfg(not(windows))]
    {
        let _ = (product, dir);
        false
    }
}

// ------------------------------------------------------------------ portable copies

/// The names of the new program before, and of the old one after it was replaced. No names that somebody would choose for
/// a copy of their own: these files get deleted.
fn beside(exe: &Path) -> [PathBuf; 2] {
    [exe.with_extension("update-new.exe"), exe.with_extension("update-old.exe")]
}

/// Remove what [`swap`] or the setup (`new.exe`) left beside the program. Not at once after a start: until the new
/// version has proved that it runs, the old one stays.
pub fn clean_beside(exe: &Path) {
    let [new, old] = beside(exe);
    for p in [new, old, exe.with_extension("new.exe")] {
        match fs::remove_file(&p) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => log::info!("old program: {e}"),
            _ => {}
        }
    }
}

/// The `tar` of Windows, which reads zip files. Windows 10 has it since version 1803.
fn tar() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe")
}

pub fn can_unpack() -> bool {
    tar().is_file()
}

/// Unpack the portable zip `zip` in its folder; gives the program in it.
#[cfg(windows)]
pub fn unpack(zip: &Path) -> io::Result<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let (Some(dir), Some(name)) = (zip.parent(), zip.file_name()) else { return Err(io::ErrorKind::InvalidInput.into()) };
    // Names without a folder: tar reads others in the code page of the system.
    let out = std::process::Command::new(tar()).arg("-xf").arg(name).current_dir(dir).creation_flags(CREATE_NO_WINDOW).output()?;
    let exe = dir.join("Tai").join("tai-app.exe");
    let mut head = [0; 2];
    if !out.status.success() || patient(|| File::open(&exe))?.read(&mut head)? != 2 || &head != b"MZ" {
        return Err(io::Error::other(format!("tar: {}, {}", out.status, String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(exe)
}

/// Put the program `new` in the place of `exe`, which is running. When it fails, `exe` is as it was.
#[cfg(windows)]
pub fn swap(new: &Path, exe: &Path) -> io::Result<()> {
    use crate::win::move_file;
    let [next, old] = beside(exe);
    for p in [&next, &old] {
        match patient(|| fs::remove_file(p)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    // Data can be on another drive.
    if fs::rename(new, &next).is_err() {
        patient(|| fs::copy(new, &next))?;
    }
    patient(|| OpenOptions::new().write(true).open(&next))?.sync_all()?;
    // Windows lets a running program be renamed, but not replaced. Only the second step waits for the disk, so that there
    // is next to no time without a program; the first one gets there with it.
    let r = patient(|| fs::rename(exe, &old)).and_then(|()| {
        patient(|| move_file(&next, exe)).inspect_err(|_| {
            if let Err(e) = patient(|| move_file(&old, exe)) {
                log::error!("the old program is at {}: {e}", old.display());
            }
        })
    });
    if r.is_err() && exe.exists() {
        let _ = fs::remove_file(&next);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;

    fn bytes(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 31 + i / 251) as u8).collect()
    }

    fn sha(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
    }

    type Answer = Box<dyn FnOnce(&mut TcpStream, Option<u64>) + Send>;

    /// A server that gives one answer per connection; the receiver gets the start of every range that was asked for.
    fn serve(answers: Vec<Answer>) -> (Source, String, mpsc::Receiver<Option<u64>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for answer in answers {
                let (mut s, _) = l.accept().unwrap();
                let mut range = None;
                for line in BufReader::new(s.try_clone().unwrap()).lines() {
                    let line = line.unwrap().to_ascii_lowercase();
                    if let Some(r) = line.strip_prefix("range: bytes=") {
                        range = r.trim_end_matches('-').parse().ok();
                    }
                    if line.is_empty() {
                        break;
                    }
                }
                let _ = tx.send(range);
                answer(&mut s, range);
            }
        });
        let source = Source { latest: format!("{url}/latest"), files: url.clone(), https: false, read: Duration::from_millis(400), pause: Duration::from_millis(1) };
        (source, format!("{url}/setup.exe"), rx)
    }

    /// The head of an answer, and as much of `data` as is sent before the connection ends.
    fn send(status: &'static str, head: String, data: Vec<u8>) -> Answer {
        Box::new(move |s, _| {
            let _ = s.write_all(format!("HTTP/1.1 {status}\r\n{head}Connection: close\r\n\r\n").as_bytes());
            let _ = s.write_all(&data);
        })
    }
    fn whole(data: &[u8], sent: usize) -> Answer {
        send("200 OK", format!("Content-Length: {}\r\n", data.len()), data[..sent].to_vec())
    }
    fn rest(data: &[u8], from: usize, sent: usize) -> Answer {
        let (all, last) = (data.len(), data.len() - 1);
        send("206 Partial Content", format!("Content-Length: {}\r\nContent-Range: bytes {from}-{last}/{all}\r\n", all - from), data[from..sent].to_vec())
    }

    struct Got {
        result: Result<PathBuf, GetError>,
        ranges: Vec<Option<u64>>,
        last: u64,
        dir: tempfile::TempDir,
    }
    fn get(data: &[u8], answers: Vec<Answer>) -> Got {
        let (source, url, rx) = serve(answers);
        let asset = Asset { name: "setup.exe".into(), url, size: data.len() as u64, sha256: sha(data) };
        let dir = tempfile::tempdir().unwrap();
        let mut last = 0;
        let result = download(&source, &asset, dir.path(), &AtomicBool::new(false), &mut |n| last = n);
        Got { result, ranges: rx.try_iter().collect(), last, dir }
    }
    fn files(dir: &Path) -> Vec<String> {
        fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
    }

    #[test]
    fn gets_a_whole_file() {
        let data = bytes(300_000);
        let g = get(&data, vec![whole(&data, data.len())]);
        assert_eq!(fs::read(g.result.unwrap()).unwrap(), data);
        assert_eq!((g.last, files(g.dir.path())), (300_000, vec!["setup.exe".to_string()]));
    }

    #[test]
    fn goes_on_after_a_break() {
        let data = bytes(300_000);
        let g = get(&data, vec![whole(&data, 100_000), rest(&data, 100_000, 180_000), send("503 Busy", "Content-Length: 0\r\n".into(), vec![]), rest(&data, 180_000, 300_000)]);
        assert_eq!(fs::read(g.result.unwrap()).unwrap(), data);
        assert_eq!(g.ranges, [None, Some(100_000), Some(180_000), Some(180_000)]);
    }

    #[test]
    fn starts_over_when_the_rest_cannot_be_had() {
        let data = bytes(200_000);
        // the whole file again, another part than asked for, no such range
        for middle in [whole(&data, 150_000), rest(&data, 50_000, 200_000), send("416 Range Not Satisfiable", "Content-Length: 0\r\n".into(), vec![])] {
            let last: Answer = Box::new({
                let data = data.clone();
                move |s: &mut TcpStream, from: Option<u64>| if let Some(f) = from { rest(&data, f as usize, 200_000)(s, from) } else { whole(&data, 200_000)(s, from) }
            });
            let g = get(&data, vec![whole(&data, 100_000), middle, last]);
            assert_eq!(fs::read(g.result.unwrap()).unwrap(), data);
        }
    }

    #[test]
    fn wrong_bytes_are_fetched_once_more() {
        let (data, mut bad) = (bytes(100_000), bytes(100_000));
        bad[70_000] ^= 1;
        let g = get(&data, vec![whole(&bad, bad.len()), whole(&data, data.len())]);
        assert_eq!(fs::read(g.result.unwrap()).unwrap(), data);
        let g = get(&data, vec![whole(&bad, bad.len()), whole(&bad, bad.len())]);
        assert!(matches!(g.result, Err(GetError::Damaged)));
        assert!(files(g.dir.path()).is_empty(), "nothing wrong stays on the disk");
        // more than GitHub has announced
        let long = bytes(100_001);
        let g = get(&data, vec![whole(&long, long.len()), whole(&long, long.len())]);
        assert!(matches!(g.result, Err(GetError::Damaged)));
    }

    #[test]
    fn gives_up() {
        let data = bytes(100_000);
        let g = get(&data, vec![send("404 Not Found", "Content-Length: 0\r\n".into(), vec![])]);
        assert!(matches!(g.result, Err(GetError::Net(_))));
        assert_eq!(g.ranges.len(), 1, "asked once");
        let busy = || send("503 Busy", "Content-Length: 0\r\n".into(), vec![]);
        let g = get(&data, (0..9).map(|_| busy()).collect());
        assert!(matches!(g.result, Err(GetError::Net(_))));
        assert_eq!(g.ranges.len(), TRIES as usize);
        // Always the start again, never more: not without end.
        let g = get(&data, (0..20).map(|_| whole(&data, 70_000)).collect());
        assert!(matches!(g.result, Err(GetError::Net(_))));
        assert!(g.ranges.len() <= 1 + TRIES as usize, "{:?}", g.ranges);
    }

    #[test]
    fn a_silent_line_is_a_break() {
        let data = bytes(100_000);
        let silent: Answer = Box::new({
            let data = data.clone();
            move |s: &mut TcpStream, r: Option<u64>| {
                whole(&data, 40_000)(s, r);
                let open = s.try_clone().unwrap();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(3));
                    drop(open);
                });
            }
        });
        let g = get(&data, vec![silent, rest(&data, 40_000, 100_000)]);
        assert_eq!(fs::read(g.result.unwrap()).unwrap(), data);
        assert_eq!(g.ranges, [None, Some(40_000)]);
    }

    #[test]
    fn can_be_stopped() {
        let data = bytes(400_000);
        let (source, url, _rx) = serve(vec![whole(&data, data.len())]);
        let asset = Asset { name: "setup.exe".into(), url, size: data.len() as u64, sha256: sha(&data) };
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let r = download(&source, &asset, dir.path(), &cancel, &mut |_| cancel.store(true, Ordering::Relaxed));
        assert!(matches!(r, Err(GetError::Cancelled)));
        assert!(!dir.path().join("setup.exe").exists());
    }

    #[test]
    #[cfg(windows)]
    fn takes_the_setup_that_still_runs() {
        let data = fs::read(r"C:\Windows\System32\PING.EXE").unwrap();
        let (source, url, rx) = serve(vec![]);
        let asset = Asset { name: "setup.exe".into(), url, size: data.len() as u64, sha256: sha(&data) };
        let root = tempfile::tempdir().unwrap();
        let dir = tmp_dir(root.path());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("setup.exe"), &data).unwrap();
        fs::write(dir.join(SETUP_STARTED), "").unwrap();
        let mut runs = std::process::Command::new(dir.join("setup.exe")).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        clean_tmp(root.path());
        let mut last = 0;
        let r = download(&source, &asset, &dir, &AtomicBool::new(false), &mut |n| last = n);
        let held = r.as_ref().map(|p| hold(p, &asset).is_ok());
        let again = std::process::Command::new(dir.join("setup.exe")).args(["-n", "1", "127.0.0.1"]).stdout(std::process::Stdio::null()).status();
        let _ = runs.kill();
        let _ = runs.wait();
        assert!(matches!(held, Ok(true)));
        assert!(again.unwrap().success());
        assert_eq!((last, rx.try_iter().count()), (asset.size, 0), "nothing was asked for");
    }

    #[test]
    fn a_held_file_is_the_published_one() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("setup.exe");
        let data = bytes(1000);
        fs::write(&p, &data).unwrap();
        let asset = Asset { name: "setup.exe".into(), url: String::new(), size: 1000, sha256: sha(&data) };
        let held = hold(&p, &asset).unwrap();
        #[cfg(windows)]
        assert!(OpenOptions::new().write(true).open(&p).is_err(), "nobody can change it");
        drop(held);
        fs::write(&p, bytes(999)).unwrap();
        assert!(matches!(hold(&p, &asset), Err(GetError::Damaged)));
        fs::write(&p, vec![0; 1000]).unwrap();
        assert!(matches!(hold(&p, &asset), Err(GetError::Damaged)));
    }

    #[test]
    fn knows_scoop() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        assert!(!is_scoop(d));
        fs::write(d.join("manifest.json"), "{}").unwrap();
        assert!(!is_scoop(d), "one alone may be anything");
        fs::write(d.join("install.json"), "{}").unwrap();
        assert!(is_scoop(d));
        assert!(!is_installed("Tai of no setup", d));
    }

    #[test]
    fn cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        clean_tmp(root);
        fs::create_dir_all(tmp_dir(root).join("1")).unwrap();
        fs::write(tmp_dir(root).join("1").join("x.part"), "x").unwrap();
        clean_tmp(root);
        assert!(!tmp_dir(root).exists() && root.join("Data").exists());
        let exe = root.join("tai-app.exe");
        for f in ["tai-app.exe", "tai-app.update-old.exe", "tai-app.update-new.exe", "tai-app.new.exe", "tai-app.old.exe"] {
            fs::write(root.join(f), f).unwrap();
        }
        clean_beside(&exe);
        // The last one is somebody's own copy.
        let left: Vec<_> = files(root).into_iter().filter(|f| f.ends_with(".exe")).collect();
        assert_eq!(left, ["tai-app.exe", "tai-app.old.exe"]);
    }

    #[test]
    #[cfg(windows)]
    fn replaces_a_running_program() {
        let dir = tempfile::tempdir().unwrap();
        let (exe, new) = (dir.path().join("tai-app.exe"), dir.path().join("fresh.bin"));
        fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut runs = std::process::Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        fs::write(&new, "new version").unwrap();
        fs::write(dir.path().join("tai-app.update-old.exe"), "left over").unwrap();
        let r = swap(&new, &exe);
        let after = fs::read(&exe).unwrap();
        // Without the new program nothing is touched.
        let again = swap(&dir.path().join("missing.bin"), &exe);
        let _ = runs.kill();
        let _ = runs.wait();
        r.unwrap();
        assert_eq!(after, b"new version");
        assert!(again.is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"new version");
        clean_beside(&exe);
        assert_eq!(files(dir.path()), ["tai-app.exe"]);
    }

    /// A virus scanner has the new program open while it is put in place.
    #[test]
    #[cfg(windows)]
    fn waits_for_a_scanner() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (exe, new) = (dir.path().join("tai-app.exe"), dir.path().join("fresh.bin"));
        fs::write(&exe, "old version").unwrap();
        fs::write(&new, "new version").unwrap();
        // Others may only read it.
        let scan = OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            drop(scan);
        });
        swap(&new, &exe).unwrap();
        t.join().unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new version");
        // One that never lets go: the old program stays, and nothing else.
        clean_beside(&exe);
        fs::write(&new, "newer version").unwrap();
        let _scan = OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        assert!(swap(&new, &exe).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"new version");
        assert_eq!(files(dir.path()), ["tai-app.exe"]);
    }

    #[test]
    #[cfg(windows)]
    fn unpacks_the_zip() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("新 版本");
        fs::create_dir_all(d.join("Tai")).unwrap();
        fs::write(d.join("Tai").join("tai-app.exe"), "MZ program").unwrap();
        let tar = |args: &[&str]| assert!(std::process::Command::new(r"C:\Windows\System32\tar.exe").args(args).current_dir(&d).status().unwrap().success());
        tar(&["-a", "-cf", "p.zip", "Tai"]);
        fs::remove_dir_all(d.join("Tai")).unwrap();
        assert_eq!(fs::read(unpack(&d.join("p.zip")).unwrap()).unwrap(), b"MZ program");
        fs::write(d.join("bad.zip"), "no zip").unwrap();
        fs::remove_dir_all(d.join("Tai")).unwrap();
        assert!(unpack(&d.join("bad.zip")).is_err());
    }

    /// Downloads the setup and the zip of the latest release: `cargo test -p tai-core -- --ignored downloads_a_release`.
    #[test]
    #[ignore]
    fn downloads_a_release() {
        let source = Source::of_build();
        let r = crate::update::fetch_latest(&source).unwrap();
        let dir = tempfile::tempdir().unwrap();
        for asset in [r.setup.unwrap(), r.zip.unwrap()] {
            let mut calls = 0;
            let p = download(&source, &asset, dir.path(), &AtomicBool::new(false), &mut |_| calls += 1).unwrap();
            println!("{} {} bytes, {calls} pieces", asset.name, fs::metadata(p).unwrap().len());
        }
    }
}
