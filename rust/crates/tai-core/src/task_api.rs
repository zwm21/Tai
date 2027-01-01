//! 外部任务与多 AI Agent 后台有效工作时长本地计时接口 (#464)。
//!
//! 解决场景：
//! - 多个 AI Agent（如 Claude Code、Codex、Alma、WorkBuddy）或批处理任务（仿真、自动化测试、视频渲染）在后台并行执行；
//! - 驻留后台空闲等待时不计时，仅在收到 `start` / `work` / `resume` 处于有效执行阶段时记入后台时长 (`BackgroundLogModels`)；
//! - 等待用户授权或输入确认（`pause`）时暂停计时，任务完成或取消（`stop`）时立即结束并落盘，TTL 超时或绑定进程退出时自动兜底回收；
//! - 同时提供本机 HTTP JSON 接口（`127.0.0.1:8909/api/v1/task`，拦截浏览器网页跨站请求）与内置 CLI 子命令（`tai-app task ...`）。

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use chrono::{Local, NaiveDateTime};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::Config;
use crate::filter::process_key;
use crate::tracker::Shared;

/// 默认本机监听端口（浏览器扩展使用 8908，任务计时接口使用 8909）。
pub const DEFAULT_PORT: u16 = 8909;
/// HTTP 接口路径。
pub const PATH: &str = "/api/v1/task";
/// 内置命令行入口首个参数（无横杠，避免 PowerShell 吞参数）。
pub const ARG: &str = "task";
/// 默认租约超时时间（秒）：若外部脚本崩溃或断电未发 `stop`，超时后自动停止计时。
pub const DEFAULT_TTL_SECS: u64 = 900;
/// 允许的最短租约（秒）。
pub const MIN_TTL_SECS: u64 = 5;
/// 允许的最长租约（秒，24 小时）。
pub const MAX_TTL_SECS: u64 = 86_400;
/// 运行时写入实际监听端口的文件名（位于 `Data/` 下），便于自定义端口时 CLI 自动发现。
const PORT_FILE: &str = "task-api-port";
/// 单个 HTTP 请求允许的最大字节数（64 KiB）。
const MAX_HTTP_BYTES: usize = 65_536;

/// 任务当前状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskState {
    Working,
    Paused,
}

/// 任务状态流转动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskAction {
    Start,
    Work,
    Pause,
    Resume,
    Stop,
}

impl TaskAction {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "start" | "begin" => Some(Self::Start),
            "work" | "working" | "heartbeat" | "ping" | "active" => Some(Self::Work),
            "pause" | "paused" | "wait" | "waiting" | "idle" => Some(Self::Pause),
            "resume" | "continue" => Some(Self::Resume),
            "stop" | "done" | "end" | "finish" | "cancel" => Some(Self::Stop),
            _ => None,
        }
    }
}

/// 外部上报的一条任务状态请求。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskRequest {
    #[serde(alias = "process", alias = "name", alias = "App", alias = "Process")]
    pub app: String,
    #[serde(alias = "event", alias = "status", alias = "state", alias = "Action", alias = "Event")]
    pub action: String,
    #[serde(
        alias = "task_id",
        alias = "taskId",
        alias = "session_id",
        alias = "sessionId",
        alias = "Id",
        skip_serializing_if = "Option::is_none"
    )]
    pub id: Option<String>,
    #[serde(alias = "ttl_seconds", alias = "ttlSeconds", alias = "Ttl", skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u64>,
    #[serde(alias = "Pid", skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(alias = "exe_path", alias = "exePath", alias = "file", alias = "Path", skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(alias = "All", skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
}

/// 当前驻留的一条活跃或已暂停任务快照（供设置页与 `GET /api/v1/task` 展示）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTask {
    pub app: String,
    pub id: String,
    pub status: TaskState,
    /// `yyyy-MM-dd HH:mm:ss`
    pub since: String,
    pub active_seconds: i64,
    pub ttl_seconds: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
}

/// 处理状态变更后的响应。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskReply {
    pub ok: bool,
    pub active_tasks: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<ActiveTask>,
}

/// 设置页展示的一键接入配置片段。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskSetup {
    pub cli: String,
    pub claude: String,
    pub codex: String,
    pub http: String,
}

/// 供 `background::Watch` 消费的应用级有效工作区间。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TaskRun {
    pub process: String,
    pub exe_path: String,
    pub since: NaiveDateTime,
    pub until: NaiveDateTime,
}

#[derive(Debug, Clone)]
struct Entry {
    app: String,
    app_key: String,
    id: String,
    exe_path: String,
    pid: Option<u32>,
    created_at: NaiveDateTime,
    /// 当前一段连续 `Working` 的起点；`Paused` 时为 `None`。
    working_since: Option<NaiveDateTime>,
    /// 之前各段已累计的有效工作秒数（不含当前 `working_since..now`）。
    accumulated_secs: i64,
    expires_at: NaiveDateTime,
}

impl Entry {
    fn state(&self) -> TaskState {
        if self.working_since.is_some() { TaskState::Working } else { TaskState::Paused }
    }

    fn total_active_secs(&self, now: NaiveDateTime) -> i64 {
        let cur = self.working_since.map_or(0, |s| (now - s).num_seconds().max(0));
        self.accumulated_secs + cur
    }

    fn to_active(&self, now: NaiveDateTime) -> ActiveTask {
        ActiveTask {
            app: self.app.clone(),
            id: self.id.clone(),
            status: self.state(),
            since: self.created_at.format("%Y-%m-%d %H:%M:%S").to_string(),
            active_seconds: self.total_active_secs(now),
            ttl_seconds: (self.expires_at - now).num_seconds().max(0),
            pid: self.pid,
        }
    }
}

#[derive(Default)]
struct Inner {
    /// `(app_key, task_id)` -> 任务条目。
    tasks: HashMap<(String, String), Entry>,
    /// `app_key` -> 该应用从 0 个 Working 任务变为 >= 1 个 Working 任务时的连续计时起点。
    /// 同一应用的多个并行会话重叠结束其中一个时，`app_since` 保持不变，直到该应用所有会话均暂停或结束。
    app_since: HashMap<String, (String, String, NaiveDateTime)>,
    /// 刚刚在两次采样之间结束或暂停的应用区间，交付给下一次 `active_runs` 后清空，保证最后一秒不丢失。
    ended_runs: Vec<TaskRun>,
    /// 有任务刚刚暂停或结束，通知 `Clock::tick` 立即将已完成的时间片写入数据库。
    flush_pending: bool,
}

/// 线程安全的外部任务状态注册表（挂在 `Shared` 上）。
#[derive(Default)]
pub struct TaskRegistry {
    inner: Mutex<Inner>,
}

fn clean_text(s: &str, max_chars: usize) -> String {
    s.trim().chars().filter(|c| !c.is_control()).take(max_chars).collect()
}

fn clamp_ttl(ttl: Option<u64>) -> chrono::Duration {
    let secs = ttl.unwrap_or(DEFAULT_TTL_SECS).clamp(MIN_TTL_SECS, MAX_TTL_SECS);
    chrono::Duration::seconds(secs as i64)
}

fn resolve_exe_for_pid(app_key: &str, pid: Option<u32>, explicit_path: Option<&str>) -> String {
    if let Some(p) = explicit_path.map(|s| clean_text(s, 512)).filter(|s| !s.is_empty()) {
        return p;
    }
    let Some(pid) = pid.filter(|&p| p > 0) else { return String::new() };
    #[cfg(windows)]
    if let Some((name, path)) = crate::win::process_identity(pid) {
        if !path.is_empty() && process_key(&name) == app_key {
            return path;
        }
    }
    #[cfg(target_os = "macos")]
    if let Some((name, path)) = crate::macos::process_identity(pid) {
        if !path.is_empty() && process_key(&name) == app_key {
            return path;
        }
    }
    let _ = (app_key, pid);
    String::new()
}

pub(crate) fn system_pid_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        crate::win::pid_alive(pid)
    }
    #[cfg(target_os = "macos")]
    {
        pid > 0 && crate::macos::process_identity(pid).is_some()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        pid > 0
    }
}

pub(crate) fn now_sec() -> NaiveDateTime {
    let n = Local::now().naive_local();
    n - chrono::Duration::nanoseconds(n.and_utc().timestamp_subsec_nanos() as i64)
}

impl Inner {
    /// 清理已过租约或绑定进程已退出的任务，并同步维护每个应用的连续 `Working` 区间 `app_since`。
    fn sync(&mut self, now: NaiveDateTime, pid_alive: impl Fn(u32) -> bool) {
        let mut reaped_end: HashMap<String, NaiveDateTime> = HashMap::new();
        self.tasks.retain(|_, e| {
            let expired = now >= e.expires_at;
            let alive = !expired && e.pid.is_none_or(&pid_alive);
            if !alive && e.working_since.is_some() {
                let end_at = if expired { e.expires_at.min(now) } else { now };
                reaped_end
                    .entry(e.app_key.clone())
                    .and_modify(|cur| *cur = (*cur).max(end_at))
                    .or_insert(end_at);
            }
            alive
        });
        if !reaped_end.is_empty() {
            self.flush_pending = true;
        }

        // 收集当前仍有 >= 1 个 Working 任务的应用。
        let mut working_apps: HashMap<String, (String, String, NaiveDateTime)> = HashMap::new();
        for e in self.tasks.values() {
            let Some(ws) = e.working_since else { continue };
            working_apps
                .entry(e.app_key.clone())
                .and_modify(|cur| {
                    if ws < cur.2 {
                        cur.2 = ws;
                    }
                    if cur.1.is_empty() && !e.exe_path.is_empty() {
                        cur.1 = e.exe_path.clone();
                    }
                })
                .or_insert_with(|| (e.app.clone(), e.exe_path.clone(), ws));
        }

        let ended_keys: Vec<String> = self.app_since.keys().filter(|k| !working_apps.contains_key(*k)).cloned().collect();
        for k in ended_keys {
            if let Some((process, exe_path, since)) = self.app_since.remove(&k) {
                let until = reaped_end.get(&k).copied().unwrap_or(now);
                if until > since {
                    self.ended_runs.push(TaskRun { process, exe_path, since, until });
                }
                self.flush_pending = true;
            }
        }
        for (k, (app, path, earliest)) in working_apps {
            self.app_since
                .entry(k)
                .and_modify(|cur| {
                    cur.0 = app.clone();
                    if cur.1.is_empty() && !path.is_empty() {
                        cur.1 = path.clone();
                    }
                })
                .or_insert((app, path, earliest));
        }
    }
}

impl TaskRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 清空全部驻留任务（关闭任务计时开关或切换到 1.x 风格时调用）。
    pub fn clear(&self) {
        let mut g = self.inner.lock();
        let had = !g.app_since.is_empty();
        g.tasks.clear();
        g.app_since.clear();
        g.ended_runs.clear();
        if had {
            g.flush_pending = true;
        }
    }

    /// 当前活跃与已暂停任务数量。
    pub fn count(&self, now: NaiveDateTime) -> usize {
        let mut g = self.inner.lock();
        g.sync(now, system_pid_alive);
        g.tasks.len()
    }

    /// 当前所有任务快照（Working 在前，按开始时间排序）。
    pub fn snapshot(&self, now: NaiveDateTime) -> Vec<ActiveTask> {
        let mut g = self.inner.lock();
        g.sync(now, system_pid_alive);
        let mut out: Vec<ActiveTask> = g.tasks.values().map(|e| e.to_active(now)).collect();
        out.sort_by(|a, b| {
            let sa = matches!(a.status, TaskState::Paused);
            let sb = matches!(b.status, TaskState::Paused);
            sa.cmp(&sb).then_with(|| a.since.cmp(&b.since)).then_with(|| a.app.cmp(&b.app)).then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    /// 应用一条外部状态变更请求。
    pub fn apply(&self, req: TaskRequest, now: NaiveDateTime) -> Result<TaskReply, String> {
        self.apply_with(req, now, system_pid_alive)
    }

    pub(crate) fn apply_with(
        &self,
        req: TaskRequest,
        now: NaiveDateTime,
        pid_alive: impl Fn(u32) -> bool,
    ) -> Result<TaskReply, String> {
        let Some(action) = TaskAction::parse(&req.action) else {
            return Err(format!(
                "Unknown action \"{}\". Expected one of: start, work, pause, resume, stop",
                clean_text(&req.action, 40)
            ));
        };
        let app = clean_text(&req.app, 120);
        if action == TaskAction::Stop && (app == "*" || (app.is_empty() && req.all)) {
            self.clear();
            return Ok(TaskReply { ok: true, active_tasks: 0, task: None });
        }
        let app_key = process_key(&app);
        if app.is_empty() || app_key.is_empty() {
            return Err("Missing \"app\" name".into());
        }

        let explicit_id = req.id.as_deref().map(|s| clean_text(s, 128)).filter(|s| !s.is_empty());
        let ttl = clamp_ttl(req.ttl);
        let pid = req.pid.filter(|&p| p > 0);
        if let Some(p) = pid {
            if action != TaskAction::Stop && !pid_alive(p) {
                return Err(format!("Process {p} is not running"));
            }
        }
        let exe_path = resolve_exe_for_pid(&app_key, pid, req.path.as_deref());

        let mut g = self.inner.lock();
        g.sync(now, &pid_alive);

        if action == TaskAction::Stop {
            if req.all || explicit_id.as_deref() == Some("*") {
                let before = g.tasks.len();
                g.tasks.retain(|(k, _), _| k != &app_key);
                if g.tasks.len() < before {
                    g.flush_pending = true;
                }
            } else if let Some(id) = explicit_id {
                if g.tasks.remove(&(app_key.clone(), id)).is_some() {
                    g.flush_pending = true;
                }
            } else if g.tasks.remove(&(app_key.clone(), "default".into())).is_some() {
                g.flush_pending = true;
            } else {
                // 未传 id 且仅有一个该应用的会话在运行时，直接结束该唯一会话，兼顾手敲命令的直觉体验。
                let matching: Vec<String> =
                    g.tasks.keys().filter(|(k, _)| k == &app_key).map(|(_, id)| id.clone()).take(2).collect();
                if matching.len() == 1 && g.tasks.remove(&(app_key.clone(), matching[0].clone())).is_some() {
                    g.flush_pending = true;
                }
            }
            g.sync(now, &pid_alive);
            return Ok(TaskReply { ok: true, active_tasks: g.tasks.len(), task: None });
        }

        let id = explicit_id.unwrap_or_else(|| "default".into());
        let key = (app_key.clone(), id.clone());
        let expires_at = now + ttl;

        let snap = match action {
            TaskAction::Start => {
                let prev_acc = g.tasks.get(&key).map_or(0, |e| e.total_active_secs(now));
                let created_at = g.tasks.get(&key).map_or(now, |e| e.created_at);
                let prev_path = g.tasks.get(&key).map(|e| e.exe_path.clone()).unwrap_or_default();
                let entry = Entry {
                    app,
                    app_key,
                    id,
                    exe_path: if exe_path.is_empty() { prev_path } else { exe_path },
                    pid,
                    created_at,
                    working_since: Some(now),
                    accumulated_secs: prev_acc,
                    expires_at,
                };
                let snap = entry.to_active(now);
                g.tasks.insert(key, entry);
                snap
            }
            TaskAction::Work | TaskAction::Resume => {
                let entry = g.tasks.entry(key).or_insert_with(|| Entry {
                    app: app.clone(),
                    app_key,
                    id,
                    exe_path: exe_path.clone(),
                    pid,
                    created_at: now,
                    working_since: Some(now),
                    accumulated_secs: 0,
                    expires_at,
                });
                entry.app = app;
                if !exe_path.is_empty() {
                    entry.exe_path = exe_path;
                }
                if pid.is_some() {
                    entry.pid = pid;
                }
                if entry.working_since.is_none() {
                    entry.working_since = Some(now);
                }
                entry.expires_at = expires_at;
                entry.to_active(now)
            }
            TaskAction::Pause => {
                let inner = &mut *g;
                if let Some(entry) = inner.tasks.get_mut(&key) {
                    if let Some(ws) = entry.working_since.take() {
                        entry.accumulated_secs += (now - ws).num_seconds().max(0);
                        inner.flush_pending = true;
                    }
                    entry.expires_at = expires_at;
                    if !exe_path.is_empty() {
                        entry.exe_path = exe_path;
                    }
                    if pid.is_some() {
                        entry.pid = pid;
                    }
                    entry.to_active(now)
                } else {
                    let entry = Entry {
                        app,
                        app_key,
                        id,
                        exe_path,
                        pid,
                        created_at: now,
                        working_since: None,
                        accumulated_secs: 0,
                        expires_at,
                    };
                    let snap = entry.to_active(now);
                    inner.tasks.insert(key, entry);
                    snap
                }
            }
            TaskAction::Stop => unreachable!(),
        };

        g.sync(now, &pid_alive);
        Ok(TaskReply { ok: true, active_tasks: g.tasks.len(), task: Some(snap) })
    }

    /// 返回当前正在有效工作（及本秒刚刚结束）的应用区间列表，以及是否需要立即落盘刷新。
    pub(crate) fn active_runs(&self, now: NaiveDateTime, pid_alive: impl Fn(u32) -> bool) -> (Vec<TaskRun>, bool) {
        let mut g = self.inner.lock();
        g.sync(now, pid_alive);
        let flush = std::mem::take(&mut g.flush_pending);
        let mut runs = std::mem::take(&mut g.ended_runs);
        runs.extend(g.app_since.values().map(|(process, exe_path, since)| TaskRun {
            process: process.clone(),
            exe_path: exe_path.clone(),
            since: *since,
            until: now.max(*since),
        }));
        (runs, flush)
    }
}

// ------------------------------------------------------------------ 本机 HTTP 服务

/// 监听 `127.0.0.1:<port>` 的轻量 HTTP JSON 服务。
pub struct TaskServer {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    port: u16,
    port_file: PathBuf,
}

impl TaskServer {
    pub fn start(shared: Arc<Shared>) -> std::io::Result<Self> {
        let port = shared.active.read().task_api.effective_port();
        Self::start_on(shared, port)
    }

    pub fn start_on(shared: Arc<Shared>, port: u16) -> std::io::Result<Self> {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let port_file = shared.data_dir.join("Data").join(PORT_FILE);
        if let Some(parent) = port_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&port_file, port.to_string());

        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let handle = std::thread::Builder::new()
            .name("tai-task-api".into())
            .spawn(move || accept_loop(listener, shared, s2))?;
        log::info!("task timing server listening on 127.0.0.1:{port}");
        Ok(Self { stop, handle: Some(handle), port, port_file })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_file(&self.port_file);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
            log::info!("task timing server on port {} stopped", self.port);
        }
    }
}

impl Drop for TaskServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>, stop: Arc<AtomicBool>) {
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => handle_http(stream, &shared),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(120)),
            Err(e) => {
                log::warn!("task timing accept: {e}");
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    }
}

struct HttpReq {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl HttpReq {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// 拒绝所有来自浏览器网页的请求（防本机回环 CSRF 伪造计时记录）。
    fn is_from_browser(&self) -> bool {
        self.headers.iter().any(|(k, _)| {
            k.eq_ignore_ascii_case("origin")
                || k.eq_ignore_ascii_case("sec-fetch-site")
                || k.eq_ignore_ascii_case("sec-fetch-mode")
                || k.eq_ignore_ascii_case("sec-fetch-dest")
        })
    }
}

fn read_http(stream: &mut TcpStream) -> Result<HttpReq, (u16, &'static str)> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() >= MAX_HTTP_BYTES {
            return Err((413, "Request header too large"));
        }
        let n = stream.read(&mut chunk).map_err(|_| (400, "Failed to read request"))?;
        if n == 0 {
            return Err((400, "Empty request"));
        }
        buf.extend_from_slice(&chunk[..n]);
    };

    let head_str = std::str::from_utf8(&buf[..header_end]).map_err(|_| (400, "Invalid UTF-8 in header"))?;
    let mut lines = head_str.split("\r\n");
    let first = lines.next().ok_or((400, "Missing request line"))?;
    let mut parts = first.split_whitespace();
    let method = parts.next().ok_or((400, "Missing method"))?.to_ascii_uppercase();
    let raw_target = parts.next().ok_or((400, "Missing path"))?;
    let path = raw_target.split('?').next().unwrap_or(raw_target).to_string();

    let mut headers = Vec::new();
    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_string();
            let v = v.trim().to_string();
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.parse::<usize>().map_err(|_| (400, "Invalid Content-Length"))?;
                if content_len > MAX_HTTP_BYTES {
                    return Err((413, "Payload too large"));
                }
            }
            headers.push((k, v));
        }
    }

    let body_start = header_end + 4;
    let mut body = Vec::with_capacity(content_len);
    if buf.len() > body_start {
        let take = (buf.len() - body_start).min(content_len);
        body.extend_from_slice(&buf[body_start..body_start + take]);
    }
    while body.len() < content_len {
        let n = stream.read(&mut chunk).map_err(|_| (400, "Incomplete request body"))?;
        if n == 0 {
            return Err((400, "Truncated request body"));
        }
        let need = content_len - body.len();
        body.extend_from_slice(&chunk[..n.min(need)]);
    }

    Ok(HttpReq { method, path, headers, body })
}

fn write_json(stream: &mut TcpStream, code: u16, reason: &str, payload: &Value) {
    let body = payload.to_string();
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn handle_http(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let req = match read_http(&mut stream) {
        Ok(r) => r,
        Err((code, msg)) => {
            write_json(&mut stream, code, "Bad Request", &json!({ "ok": false, "error": msg }));
            return;
        }
    };

    if req.method == "OPTIONS" || req.is_from_browser() {
        write_json(&mut stream, 403, "Forbidden", &json!({ "ok": false, "error": "Browser requests are not allowed" }));
        return;
    }

    if req.path != PATH {
        write_json(&mut stream, 404, "Not Found", &json!({ "ok": false, "error": "Not found" }));
        return;
    }

    if !shared.active.read().task_api.is_enabled {
        write_json(&mut stream, 403, "Forbidden", &json!({ "ok": false, "error": "Task timing interface is turned off in Tai" }));
        return;
    }

    let now = now_sec();
    match req.method.as_str() {
        "GET" => {
            let tasks = shared.tasks.snapshot(now);
            write_json(&mut stream, 200, "OK", &json!({ "ok": true, "tasks": tasks }));
        }
        "POST" => {
            let is_json = req
                .header("content-type")
                .is_some_and(|ct| ct.trim_start().to_ascii_lowercase().starts_with("application/json"));
            if !is_json {
                write_json(
                    &mut stream,
                    415,
                    "Unsupported Media Type",
                    &json!({ "ok": false, "error": "Content-Type must be application/json" }),
                );
                return;
            }
            let parsed: TaskRequest = match serde_json::from_slice(&req.body) {
                Ok(r) => r,
                Err(e) => {
                    write_json(&mut stream, 400, "Bad Request", &json!({ "ok": false, "error": format!("Invalid JSON: {e}") }));
                    return;
                }
            };
            match shared.tasks.apply(parsed, now) {
                Ok(reply) => {
                    shared.notify_task_change();
                    write_json(&mut stream, 200, "OK", &serde_json::to_value(reply).unwrap_or_else(|_| json!({ "ok": true })));
                }
                Err(err) => {
                    write_json(&mut stream, 400, "Bad Request", &json!({ "ok": false, "error": err }));
                }
            }
        }
        _ => {
            write_json(&mut stream, 405, "Method Not Allowed", &json!({ "ok": false, "error": "Method not allowed" }));
        }
    }
}

// ------------------------------------------------------------------ 一键接入配置片段

fn hook_json(exe_slash: &str, app_name: &str, port_arg: &str) -> String {
    let cmd = format!("\"{exe_slash}\" {ARG} hook --app {app_name}{port_arg}");
    let one = |matcher: Option<&str>| match matcher {
        Some(m) => json!([{ "matcher": m, "hooks": [{ "type": "command", "command": cmd }] }]),
        None => json!([{ "hooks": [{ "type": "command", "command": cmd }] }]),
    };
    let hooks = json!({
        "hooks": {
            "UserPromptSubmit": one(None),
            "PreToolUse": one(None),
            "PostToolUse": one(None),
            "PermissionRequest": one(None),
            "Notification": one(Some("permission_prompt|idle_prompt|elicitation_dialog")),
            "Stop": one(None),
        }
    });
    serde_json::to_string_pretty(&hooks).unwrap_or_default()
}

/// 生成设置页展示的 CLI / Claude Code Hooks / Codex Hooks / HTTP JSON 配置示例。
pub fn setup(exe: &Path, root: Option<&Path>, port: u16) -> TaskSetup {
    let port = if port == 0 { DEFAULT_PORT } else { port };
    let port_arg = if port == DEFAULT_PORT { String::new() } else { format!(" --port {port}") };
    let exe_native = exe.display().to_string();
    // 在 JSON command 中统一使用正斜杠，兼容 Windows cmd.exe / PowerShell / Git Bash 与 macOS sh。
    let exe_slash = exe_native.replace('\\', "/");
    let env_prefix = root.map_or_else(String::new, |r| {
        if cfg!(windows) {
            format!("$env:TAI_ROOT=\"{}\"; ", r.display())
        } else {
            format!("TAI_ROOT=\"{}\" ", r.display())
        }
    });
    let call = if cfg!(windows) { format!("{env_prefix}& \"{exe_native}\"") } else { format!("{env_prefix}\"{exe_native}\"") };
    let cli = format!(
        "{call} {ARG} start Claude --id session-1{port_arg}\n\
         {call} {ARG} pause Claude --id session-1{port_arg}\n\
         {call} {ARG} resume Claude --id session-1{port_arg}\n\
         {call} {ARG} stop Claude --id session-1{port_arg}\n\
         {call} {ARG} run Simulation{port_arg} -- python train.py"
    );
    let claude = hook_json(&exe_slash, "Claude", &port_arg);
    let codex = hook_json(&exe_slash, "Codex", &port_arg);
    let http = format!(
        "POST http://127.0.0.1:{port}{PATH}\n\
         Content-Type: application/json\n\n\
         {{\"app\": \"Alma\", \"action\": \"start\", \"id\": \"task-1\", \"ttl\": {DEFAULT_TTL_SECS}}}\n\
         {{\"app\": \"Alma\", \"action\": \"work\", \"id\": \"task-1\"}}\n\
         {{\"app\": \"Alma\", \"action\": \"pause\", \"id\": \"task-1\"}}\n\
         {{\"app\": \"Alma\", \"action\": \"resume\", \"id\": \"task-1\"}}\n\
         {{\"app\": \"Alma\", \"action\": \"stop\", \"id\": \"task-1\"}}"
    );
    TaskSetup { cli, claude, codex, http }
}

// ------------------------------------------------------------------ 内置 CLI 客户端 (`tai-app task ...`)

fn discover_port(root: &Path, explicit: Option<u16>) -> u16 {
    if let Some(p) = explicit.filter(|&p| p > 0) {
        return p;
    }
    if let Some(p) = std::env::var("TAI_TASK_PORT").ok().and_then(|s| s.trim().parse::<u16>().ok()).filter(|&p| p > 0) {
        return p;
    }
    if let Some(p) = std::fs::read_to_string(root.join("Data").join(PORT_FILE))
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
        .filter(|&p| p > 0)
    {
        return p;
    }
    Config::peek(&root.join("Data").join("AppConfig.json"))
        .map(|c| c.task_api.effective_port())
        .unwrap_or(DEFAULT_PORT)
}

fn send_http(port: u16, method: &str, body: Option<&TaskRequest>) -> Result<(u16, Value), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(600))
        .map_err(|e| format!("Cannot connect to Tai on 127.0.0.1:{port}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let payload = match body {
        Some(b) => serde_json::to_string(b).map_err(|e| e.to_string())?,
        None => String::new(),
    };
    let req = if method == "POST" {
        format!(
            "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            payload.len()
        )
    } else {
        format!("GET {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
    };
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let mut resp = String::new();
    stream.read_to_string(&mut resp).map_err(|e| e.to_string())?;
    let (head, raw_body) = resp.split_once("\r\n\r\n").ok_or_else(|| "Invalid HTTP response from Tai".to_string())?;
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(500);
    let val: Value = serde_json::from_str(raw_body).unwrap_or_else(|_| json!({ "ok": false, "error": raw_body.trim() }));
    Ok((status, val))
}

/// 解析 Claude Code / Codex Hooks 传入的 JSON 事件，映射为对应的 `TaskRequest`。
/// 返回 `None` 表示该事件无需变更计时状态（例如空输入、普通提示通知或 `SessionStart`）。
pub fn parse_hook_payload(default_app: &str, json_bytes: &[u8]) -> Option<TaskRequest> {
    let v: Value = serde_json::from_slice(json_bytes).ok()?;
    let event = v
        .get("hook_event_name")
        .or_else(|| v.get("event"))
        .or_else(|| v.get("type"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let session_id = v
        .get("session_id")
        .or_else(|| v.get("sessionId"))
        .or_else(|| v.get("thread-id"))
        .or_else(|| v.get("thread_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let action = match event {
        "UserPromptSubmit" => "start",
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "SubagentStart" | "SubagentStop" => "work",
        "PermissionRequest" => "pause",
        "Notification" => {
            let kind = v
                .get("notification_type")
                .or_else(|| v.get("type"))
                .or_else(|| v.get("matcher"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            match kind {
                "permission_prompt" | "elicitation_dialog" | "idle_prompt" => "pause",
                _ => return None,
            }
        }
        "Stop" | "SessionEnd" | "agent-turn-complete" => "stop",
        _ => return None,
    };

    Some(TaskRequest {
        app: default_app.to_string(),
        action: action.into(),
        id: session_id,
        ttl: Some(DEFAULT_TTL_SECS),
        pid: None,
        path: None,
        all: false,
    })
}

fn print_usage() {
    eprintln!(
        "Usage:\n  \
         tai-app task <start|work|pause|resume|stop> <app> [--id <id>] [--ttl <secs>] [--pid <pid>] [--path <exe>] [--all] [--port <port>]\n  \
         tai-app task status [--port <port>]\n  \
         tai-app task run <app> [--id <id>] [--port <port>] -- <command> [args...]\n  \
         tai-app task hook [--app <name>] [--port <port>]"
    );
}

/// 执行 `tai-app task ...` 命令行子命令，返回进程退出码。
pub fn run_cli(root: &Path) -> i32 {
    let args: Vec<String> = std::env::args().skip(2).collect();
    run_cli_args(root, &args)
}

fn run_cli_args(root: &Path, args: &[String]) -> i32 {
    let Some(sub) = args.first().map(String::as_str) else {
        print_usage();
        return 2;
    };

    match sub {
        "-h" | "--help" | "help" => {
            print_usage();
            0
        }
        "status" | "list" => {
            let mut port = None;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--port" && i + 1 < args.len() {
                    port = args[i + 1].parse::<u16>().ok();
                    i += 2;
                } else {
                    eprintln!("Unknown option: {}", args[i]);
                    return 2;
                }
            }
            match send_http(discover_port(root, port), "GET", None) {
                Ok((200, val)) => {
                    println!("{}", serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string()));
                    0
                }
                Ok((_, val)) => {
                    eprintln!("{}", val.get("error").and_then(Value::as_str).unwrap_or("Request refused"));
                    1
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        "hook" | "claude-hook" | "codex-hook" => {
            let mut app = if sub == "codex-hook" { "Codex".to_string() } else { "Claude".to_string() };
            let mut port = None;
            let mut payload_arg: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--app" if i + 1 < args.len() => {
                        app = args[i + 1].clone();
                        i += 2;
                    }
                    "--port" if i + 1 < args.len() => {
                        port = args[i + 1].parse::<u16>().ok();
                        i += 2;
                    }
                    s if s.trim_start().starts_with('{') => {
                        payload_arg = Some(s.to_string());
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            let mut bytes = Vec::new();
            if let Some(p) = payload_arg {
                bytes = p.into_bytes();
            } else {
                let _ = std::io::stdin().take(MAX_HTTP_BYTES as u64).read_to_end(&mut bytes);
            }
            // Hook 模式下标准输出必须保持为空（Claude Code / Codex 会解析 Stop 钩子的 stdout 控制行为），且无论 Tai 是否运行都退出 0。
            if let Some(req) = parse_hook_payload(&app, &bytes) {
                let _ = send_http(discover_port(root, port), "POST", Some(&req));
            }
            0
        }
        "run" => run_wrapped_command(root, &args[1..]),
        other => {
            if TaskAction::parse(other).is_none() {
                eprintln!("Unknown task command: {other}");
                print_usage();
                return 2;
            }
            let mut app: Option<String> = None;
            let mut id: Option<String> = None;
            let mut ttl: Option<u64> = None;
            let mut pid: Option<u32> = None;
            let mut path: Option<String> = None;
            let mut port: Option<u16> = None;
            let mut all = false;
            let mut quiet = false;

            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--app" if i + 1 < args.len() => {
                        app = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--id" if i + 1 < args.len() => {
                        id = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--ttl" if i + 1 < args.len() => {
                        ttl = args[i + 1].parse::<u64>().ok();
                        i += 2;
                    }
                    "--pid" if i + 1 < args.len() => {
                        pid = args[i + 1].parse::<u32>().ok();
                        i += 2;
                    }
                    "--path" if i + 1 < args.len() => {
                        path = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--port" if i + 1 < args.len() => {
                        port = args[i + 1].parse::<u16>().ok();
                        i += 2;
                    }
                    "--all" => {
                        all = true;
                        i += 1;
                    }
                    "-q" | "--quiet" => {
                        quiet = true;
                        i += 1;
                    }
                    s if !s.starts_with('-') && app.is_none() => {
                        app = Some(s.to_string());
                        i += 1;
                    }
                    s => {
                        eprintln!("Unexpected argument: {s}");
                        return 2;
                    }
                }
            }

            let req = TaskRequest {
                app: app.unwrap_or_default(),
                action: other.to_string(),
                id,
                ttl,
                pid,
                path,
                all,
            };
            match send_http(discover_port(root, port), "POST", Some(&req)) {
                Ok((200, val)) => {
                    if !quiet {
                        println!("{val}");
                    }
                    0
                }
                Ok((_, val)) => {
                    if !quiet {
                        eprintln!("{}", val.get("error").and_then(Value::as_str).unwrap_or("Request refused"));
                    }
                    1
                }
                Err(e) => {
                    if !quiet {
                        eprintln!("{e}");
                    }
                    1
                }
            }
        }
    }
}

/// `tai-app task run <app> [--id <id>] [--port <port>] -- <cmd> [args...]`：
/// 包装任意命令或仿真/渲染脚本，运行期间每 60 秒自动续期心跳，退出时自动发送 `stop`。
fn run_wrapped_command(root: &Path, rest: &[String]) -> i32 {
    let mut app: Option<String> = None;
    let mut id: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut cmd_start: Option<usize> = None;

    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--" => {
                cmd_start = Some(i + 1);
                break;
            }
            "--id" if i + 1 < rest.len() => {
                id = Some(rest[i + 1].clone());
                i += 2;
            }
            "--port" if i + 1 < rest.len() => {
                port = rest[i + 1].parse::<u16>().ok();
                i += 2;
            }
            "--app" if i + 1 < rest.len() => {
                app = Some(rest[i + 1].clone());
                i += 2;
            }
            s if !s.starts_with('-') && app.is_none() => {
                app = Some(s.to_string());
                i += 1;
            }
            _ => {
                cmd_start = Some(i);
                break;
            }
        }
    }

    let Some(app) = app.filter(|a| !a.trim().is_empty()) else {
        eprintln!("Missing <app> name for `task run`");
        print_usage();
        return 2;
    };
    let cmd_slice = cmd_start.and_then(|idx| rest.get(idx..)).unwrap_or(&[]);
    let Some((prog, prog_args)) = cmd_slice.split_first() else {
        eprintln!("Missing command after `task run {app} --`");
        print_usage();
        return 2;
    };

    let own_pid = std::process::id();
    let task_id = id.unwrap_or_else(|| format!("run-{own_pid}"));
    let port = discover_port(root, port);

    let start_req = TaskRequest {
        app: app.clone(),
        action: "start".into(),
        id: Some(task_id.clone()),
        ttl: Some(180),
        pid: Some(own_pid),
        path: None,
        all: false,
    };
    let _ = send_http(port, "POST", Some(&start_req));

    let mut child = match std::process::Command::new(prog).args(prog_args).spawn() {
        Ok(c) => c,
        Err(e) => {
            let stop_req = TaskRequest { app, action: "stop".into(), id: Some(task_id), ..Default::default() };
            let _ = send_http(port, "POST", Some(&stop_req));
            eprintln!("Failed to start {prog}: {e}");
            return 127;
        }
    };

    let done = Arc::new(AtomicBool::new(false));
    let done_bg = done.clone();
    let (bg_app, bg_id) = (app.clone(), task_id.clone());
    let beat = std::thread::spawn(move || {
        while !done_bg.load(Ordering::SeqCst) {
            for _ in 0..300 {
                if done_bg.load(Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            let req = TaskRequest {
                app: bg_app.clone(),
                action: "work".into(),
                id: Some(bg_id.clone()),
                ttl: Some(180),
                pid: Some(own_pid),
                path: None,
                all: false,
            };
            let _ = send_http(port, "POST", Some(&req));
        }
    });

    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
    done.store(true, Ordering::SeqCst);
    let _ = beat.join();

    let stop_req = TaskRequest { app, action: "stop".into(), id: Some(task_id), ..Default::default() };
    let _ = send_http(port, "POST", Some(&stop_req));
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn at(s: i64) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap().and_hms_opt(10, 0, 0).unwrap() + chrono::Duration::seconds(s)
    }

    fn req(app: &str, action: &str, id: Option<&str>) -> TaskRequest {
        TaskRequest {
            app: app.into(),
            action: action.into(),
            id: id.map(str::to_string),
            ttl: Some(60),
            pid: None,
            path: None,
            all: false,
        }
    }

    #[test]
    fn lifecycle_and_parallel_sessions() {
        let reg = TaskRegistry::new();
        let alive = |_: u32| true;

        // 两个并行会话：Claude s1 在 t=0 开始，Claude s2 在 t=10 开始，Codex c1 在 t=5 开始
        reg.apply_with(req("Claude", "start", Some("s1")), at(0), alive).unwrap();
        reg.apply_with(req("Codex", "start", Some("c1")), at(5), alive).unwrap();
        reg.apply_with(req("Claude", "start", Some("s2")), at(10), alive).unwrap();
        assert_eq!(reg.count(at(12)), 3);

        let (runs, flush) = reg.active_runs(at(12), alive);
        assert!(!flush);
        assert_eq!(runs.len(), 2);
        let claude = runs.iter().find(|r| r.process == "Claude").unwrap();
        assert_eq!((claude.since, claude.until), (at(0), at(12)));

        // t=20 时 s1 暂停等待用户确认，但 s2 仍在工作 -> Claude 应用级有效工作区间连续不中断
        reg.apply_with(req("Claude", "pause", Some("s1")), at(20), alive).unwrap();
        let (runs, _) = reg.active_runs(at(25), alive);
        let claude = runs.iter().find(|r| r.process == "Claude").unwrap();
        assert_eq!((claude.since, claude.until), (at(0), at(25)));

        // t=30 时 s2 也暂停 -> 当次采样交付完整收尾区间 (0..30) 并请求立即 flush；下一秒起不再产出 Claude
        reg.apply_with(req("Claude", "pause", Some("s2")), at(30), alive).unwrap();
        let (runs, flush) = reg.active_runs(at(30), alive);
        assert!(flush);
        let claude = runs.iter().find(|r| r.process == "Claude").unwrap();
        assert_eq!((claude.since, claude.until), (at(0), at(30)));
        let (runs_after, _) = reg.active_runs(at(31), alive);
        assert!(runs_after.iter().all(|r| r.process != "Claude"));
        assert!(runs_after.iter().any(|r| r.process == "Codex"));

        // 快照保留已暂停会话及各自已累计的有效工作秒数（s1=20s, s2=20s）
        let snap = reg.snapshot(at(40));
        let s1 = snap.iter().find(|t| t.id == "s1").unwrap();
        let s2 = snap.iter().find(|t| t.id == "s2").unwrap();
        assert_eq!((s1.status, s1.active_seconds), (TaskState::Paused, 20));
        assert_eq!((s2.status, s2.active_seconds), (TaskState::Paused, 20));

        // t=45 时 s1 恢复执行 -> 开启新一段连续区间 since=at(45)，暂停期间 (30..45) 绝不计入
        reg.apply_with(req("Claude", "resume", Some("s1")), at(45), alive).unwrap();
        let (runs, _) = reg.active_runs(at(50), alive);
        let claude = runs.iter().find(|r| r.process == "Claude").unwrap();
        assert_eq!((claude.since, claude.until), (at(45), at(50)));

        // t=55 时结束 s1 与 s2 -> 当次采样交付收尾区间 (45..55)，下一秒仅剩 Codex
        reg.apply_with(req("Claude", "stop", Some("s1")), at(55), alive).unwrap();
        reg.apply_with(req("Claude", "stop", Some("s2")), at(55), alive).unwrap();
        let (runs, flush) = reg.active_runs(at(55), alive);
        assert!(flush);
        let claude = runs.iter().find(|r| r.process == "Claude").unwrap();
        assert_eq!((claude.since, claude.until), (at(45), at(55)));
        let (runs_next, _) = reg.active_runs(at(56), alive);
        assert_eq!(runs_next.len(), 1);
        assert_eq!(runs_next[0].process, "Codex");
    }

    #[test]
    fn ttl_and_dead_pid_auto_reap() {
        let reg = TaskRegistry::new();
        let dead = Arc::new(AtomicBool::new(false));
        let d2 = dead.clone();
        let pid_check = move |p: u32| p != 4242 || !d2.load(Ordering::SeqCst);

        let mut r1 = req("Alma", "start", Some("job1"));
        r1.ttl = Some(10);
        reg.apply_with(r1, at(0), &pid_check).unwrap();

        let mut r2 = req("WorkBuddy", "start", Some("job2"));
        r2.pid = Some(4242);
        r2.ttl = Some(300);
        reg.apply_with(r2, at(0), &pid_check).unwrap();

        assert_eq!(reg.active_runs(at(9), &pid_check).0.len(), 2);
        // Alma 在 t=10 到期自动回收，收尾区间截断在 expires_at=at(10)，下一秒仅剩 WorkBuddy
        let (runs, flush) = reg.active_runs(at(11), &pid_check);
        assert!(flush);
        let alma = runs.iter().find(|r| r.process == "Alma").unwrap();
        assert_eq!((alma.since, alma.until), (at(0), at(10)));
        assert_eq!(reg.active_runs(at(11), &pid_check).0.len(), 1);

        // WorkBuddy 绑定的 PID 4242 退出后自动回收
        dead.store(true, Ordering::SeqCst);
        let (_, flush) = reg.active_runs(at(12), &pid_check);
        assert!(flush);
        assert!(reg.active_runs(at(13), &pid_check).0.is_empty());
    }

    #[test]
    fn hook_payloads_map_cleanly() {
        let p = |s: &str| parse_hook_payload("Claude", s.as_bytes());
        let r = p(r#"{"hook_event_name":"UserPromptSubmit","session_id":"abc"}"#).unwrap();
        assert_eq!((r.app.as_str(), r.action.as_str(), r.id.as_deref()), ("Claude", "start", Some("abc")));

        let r = p(r#"{"hook_event_name":"PreToolUse","session_id":"abc"}"#).unwrap();
        assert_eq!(r.action, "work");

        let r = p(r#"{"hook_event_name":"PermissionRequest","session_id":"abc"}"#).unwrap();
        assert_eq!(r.action, "pause");

        let r = p(r#"{"hook_event_name":"Notification","notification_type":"permission_prompt","session_id":"abc"}"#).unwrap();
        assert_eq!(r.action, "pause");

        let r = p(r#"{"hook_event_name":"Notification","type":"idle_prompt","session_id":"abc"}"#).unwrap();
        assert_eq!(r.action, "pause");

        assert!(p(r#"{"hook_event_name":"Notification","notification_type":"auth_success","session_id":"abc"}"#).is_none());
        assert!(p(r#"{"hook_event_name":"SessionStart","session_id":"abc"}"#).is_none());

        let r = p(r#"{"hook_event_name":"Stop","session_id":"abc"}"#).unwrap();
        assert_eq!(r.action, "stop");

        let r = parse_hook_payload("Codex", br#"{"type":"agent-turn-complete","thread-id":"t-99"}"#).unwrap();
        assert_eq!((r.app.as_str(), r.action.as_str(), r.id.as_deref()), ("Codex", "stop", Some("t-99")));
    }

    #[test]
    fn http_server_handles_cli_and_blocks_browser_csrf() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.task_api.is_enabled = true;
        let shared = Shared::new(Arc::new(Db::open_in_memory().unwrap()), dir.path().to_path_buf(), cfg);
        let mut srv = TaskServer::start_on(shared.clone(), 0).unwrap();
        let port = srv.port();
        assert_eq!(discover_port(dir.path(), None), port);

        // CLI start / status / stop 全链路
        assert_eq!(
            run_cli_args(
                dir.path(),
                &["start".into(), "Claude".into(), "--id".into(), "s1".into(), "--quiet".into()]
            ),
            0
        );
        let (code, list) = send_http(port, "GET", None).unwrap();
        assert_eq!(code, 200);
        assert_eq!(list["tasks"].as_array().unwrap().len(), 1);
        assert_eq!(list["tasks"][0]["app"], "Claude");

        // 模拟浏览器网页发起带 Origin 或 Sec-Fetch-Mode 的跨站请求 -> 403 Forbidden
        for hdr in ["Origin: https://evil.example\r\n", "Sec-Fetch-Mode: no-cors\r\n"] {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let body = r#"{"app":"Fake","action":"start"}"#;
            let raw = format!(
                "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{hdr}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            s.write_all(raw.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            assert!(out.starts_with("HTTP/1.1 403"), "{out}");
        }
        assert_eq!(shared.tasks.count(now_sec()), 1, "browser requests never alter tasks");

        // 表单 Content-Type -> 415 Unsupported Media Type
        {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let body = r#"{"app":"Fake","action":"start"}"#;
            let raw = format!(
                "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            s.write_all(raw.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            assert!(out.starts_with("HTTP/1.1 415"), "{out}");
        }

        assert_eq!(run_cli_args(dir.path(), &["stop".into(), "Claude".into(), "--quiet".into()]), 0);
        assert_eq!(shared.tasks.count(now_sec()), 0);
        srv.stop();
        assert!(!dir.path().join("Data").join(PORT_FILE).exists());
    }
}
