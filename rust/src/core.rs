//! All server work. No GUI code here — same split as the Python app,
//! so this file easy to test on its own.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

// Windows: CREATE_NO_WINDOW — Start par pichhe koi terminal window nahi aayegi.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const LOCAL_MODEL_ID: &str = "local-model";

// ---------- paths: everything lives in the folder that holds the app/exe ----------
pub fn app_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn settings_file() -> PathBuf {
    app_dir().join("settings.json")
}
pub fn profiles_file() -> PathBuf {
    app_dir().join("api_profiles.json")
}
pub fn log_file() -> PathBuf {
    app_dir().join("llama-server.log")
}
pub fn default_engine_dir() -> PathBuf {
    app_dir().join("llama.cpp")
}
pub fn default_models_dir() -> PathBuf {
    app_dir().join("models")
}
pub fn downloads_dir() -> PathBuf {
    app_dir().join("downloads")
}

// ---------- settings ----------
#[derive(Debug, Clone)]
pub struct Settings {
    pub engine: String,
    pub models_folder: String,
    pub model: String,
    pub port: u32,
    pub context: u32,
    pub threads: u32,
    pub parallel: u32,
    pub gpu_layers: u32,
    pub flash_attn: String, // auto | on | off
    pub api_key: String,
    pub enforce_key: bool,
    pub mode: String, // local | remote
    pub remote_name: String,
    pub remote_model: String,
    pub remote_url: String,
    pub remote_key: String,
    pub remote_context: u32,
    pub remote_output: u32,
}

fn cpu_threads() -> u32 {
    let n = std::thread::available_parallelism()
        .map(|v| v.get() as i64)
        .unwrap_or(4);
    (n - 1).max(1) as u32
}

pub fn rand_key() -> String {
    // No rand crate needed: time + pid mix, hex encoded. Good enough for a local key.
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = t ^ ((std::process::id() as u64) << 32) ^ 0x9E3779B97F4A7C15u64;
    let mut out = String::from("sk-local-");
    for _ in 0..24 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push_str(&format!("{:x}", x & 0xF));
    }
    out
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            engine: default_engine_dir().to_string_lossy().to_string(),
            models_folder: default_models_dir().to_string_lossy().to_string(),
            model: String::new(),
            port: 8080,
            context: 16384,
            threads: cpu_threads(),
            parallel: 1,
            gpu_layers: 0,
            flash_attn: "auto".to_string(),
            api_key: rand_key(),
            enforce_key: true,
            mode: "local".to_string(),
            remote_name: "My Remote API".to_string(),
            remote_model: "gpt-4o".to_string(),
            remote_url: "https://api.openai.com/v1".to_string(),
            remote_key: String::new(),
            remote_context: 128000,
            remote_output: 8192,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Settings::default();
        if let Ok(text) = fs::read_to_string(settings_file()) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(o) = v.as_object() {
                    // Only keys that exist in defaults are accepted (like the Python app).
                    let get_s = |k: &str, cur: &str| -> String {
                        o.get(k).and_then(|x| x.as_str()).map(|x| x.to_string()).unwrap_or_else(|| cur.to_string())
                    };
                    let get_u = |k: &str, cur: u32| -> u32 {
                        o.get(k).and_then(|x| x.as_u64()).map(|x| x as u32).unwrap_or(cur)
                    };
                    let get_b = |k: &str, cur: bool| -> bool {
                        o.get(k).and_then(|x| x.as_bool()).unwrap_or(cur)
                    };
                    if o.contains_key("engine") { s.engine = get_s("engine", &s.engine); }
                    if o.contains_key("models_folder") { s.models_folder = get_s("models_folder", &s.models_folder); }
                    if o.contains_key("model") { s.model = get_s("model", &s.model); }
                    if o.contains_key("port") { s.port = get_u("port", s.port); }
                    if o.contains_key("context") { s.context = get_u("context", s.context); }
                    if o.contains_key("threads") { s.threads = get_u("threads", s.threads); }
                    if o.contains_key("parallel") { s.parallel = get_u("parallel", s.parallel); }
                    if o.contains_key("gpu_layers") { s.gpu_layers = get_u("gpu_layers", s.gpu_layers); }
                    if o.contains_key("flash_attn") { s.flash_attn = get_s("flash_attn", &s.flash_attn); }
                    if o.contains_key("api_key") { s.api_key = get_s("api_key", &s.api_key); }
                    if o.contains_key("enforce_key") { s.enforce_key = get_b("enforce_key", s.enforce_key); }
                    if o.contains_key("mode") { s.mode = get_s("mode", &s.mode); }
                    if o.contains_key("remote_name") { s.remote_name = get_s("remote_name", &s.remote_name); }
                    if o.contains_key("remote_model") { s.remote_model = get_s("remote_model", &s.remote_model); }
                    if o.contains_key("remote_url") { s.remote_url = get_s("remote_url", &s.remote_url); }
                    if o.contains_key("remote_key") { s.remote_key = get_s("remote_key", &s.remote_key); }
                    if o.contains_key("remote_context") { s.remote_context = get_u("remote_context", s.remote_context); }
                    if o.contains_key("remote_output") { s.remote_output = get_u("remote_output", s.remote_output); }
                }
            }
        }
        // Empty saved folder means: use the default folder next to the app.
        if s.engine.trim().is_empty() {
            s.engine = default_engine_dir().to_string_lossy().to_string();
        }
        if s.models_folder.trim().is_empty() {
            s.models_folder = default_models_dir().to_string_lossy().to_string();
        }
        s.clamp();
        s
    }

    pub fn clamp(&mut self) {
        self.port = self.port.clamp(1, 65535);
        self.context = self.context.clamp(512, 1_048_576);
        self.threads = self.threads.min(256);
        self.parallel = self.parallel.clamp(1, 16);
        self.gpu_layers = self.gpu_layers.min(999);
        self.remote_context = self.remote_context.clamp(512, 4_000_000);
        self.remote_output = self.remote_output.clamp(128, 1_000_000);
        if self.mode != "local" && self.mode != "remote" {
            self.mode = "local".to_string();
        }
        if self.flash_attn != "auto" && self.flash_attn != "on" && self.flash_attn != "off" {
            self.flash_attn = "auto".to_string();
        }
    }

    pub fn save(&self) {
        let v = serde_json::json!({
            "engine": self.engine,
            "models_folder": self.models_folder,
            "model": self.model,
            "port": self.port,
            "context": self.context,
            "threads": self.threads,
            "parallel": self.parallel,
            "gpu_layers": self.gpu_layers,
            "flash_attn": self.flash_attn,
            "api_key": self.api_key,
            "enforce_key": self.enforce_key,
            "mode": self.mode,
            "remote_name": self.remote_name,
            "remote_model": self.remote_model,
            "remote_url": self.remote_url,
            "remote_key": self.remote_key,
            "remote_context": self.remote_context,
            "remote_output": self.remote_output,
        });
        if let Ok(text) = serde_json::to_string_pretty(&v) {
            let _ = fs::write(settings_file(), text);
        }
    }
}

// ---------- profiles (remote API saves) ----------
pub type Profiles = HashMap<String, Profile>;

#[derive(Debug, Clone)]
pub struct Profile {
    pub model: String,
    pub url: String,
    pub key: String,
    pub context: String,
    pub output: String,
}

pub fn load_profiles() -> Profiles {
    let mut out = Profiles::new();
    if let Ok(text) = fs::read_to_string(profiles_file()) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(o) = v.as_object() {
                for (name, pv) in o {
                    let g = |k: &str| pv.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    out.insert(name.clone(), Profile {
                        model: g("model"), url: g("url"), key: g("key"),
                        context: g("context"), output: g("output"),
                    });
                }
            }
        }
    }
    out
}

pub fn save_profiles(p: &Profiles) {
    let mut obj = serde_json::Map::new();
    for (name, pr) in p {
        obj.insert(name.clone(), serde_json::json!({
            "model": pr.model, "url": pr.url, "key": pr.key,
            "context": pr.context, "output": pr.output,
        }));
    }
    if let Ok(text) = serde_json::to_string_pretty(&serde_json::Value::Object(obj)) {
        let _ = fs::write(profiles_file(), text);
    }
}

// ---------- models ----------
#[derive(Debug, Clone)]
pub struct ModelInfo {
    pub name: String,
    pub size_bytes: u64,
}

pub fn fmt_size(b: u64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let mut i = 0;
    let mut v = b as f64;
    while v >= 1024.0 && i < 3 {
        v /= 1024.0;
        i += 1;
    }
    format!("{:.1} {}", v, units[i])
}

pub fn list_models(dir: &Path) -> Vec<ModelInfo> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let is_gguf = p.extension().map(|x| x.eq_ignore_ascii_case("gguf")).unwrap_or(false);
            if is_gguf {
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                out.push(ModelInfo { name: e.file_name().to_string_lossy().to_string(), size_bytes: size });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

// ---------- engine download ----------
pub struct EngineAsset {
    pub tag: String,
    pub url: String,
    pub filename: String,
    pub size: u64,
}

pub fn latest_engine_asset() -> Result<EngineAsset, String> {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let suffix = format!("bin-win-cpu-{}.zip", arch);
    let client = reqwest::blocking::Client::builder()
        .user_agent("ModelDock")
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let releases: serde_json::Value = client
        .get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10")
        .header("Accept", "application/vnd.github+json")
        .send().map_err(|e| e.to_string())?
        .error_for_status().map_err(|e| e.to_string())?
        .json().map_err(|e| e.to_string())?;
    if let Some(list) = releases.as_array() {
        for rel in list {
            let tag = rel.get("tag_name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if let Some(assets) = rel.get("assets").and_then(|x| x.as_array()) {
                for a in assets {
                    let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
                    if name.ends_with(&suffix) {
                        return Ok(EngineAsset {
                            tag,
                            url: a.get("browser_download_url").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            filename: name.to_string(),
                            size: a.get("size").and_then(|x| x.as_u64()).unwrap_or(0),
                        });
                    }
                }
            }
        }
    }
    Err(format!("No Windows build ({}) found in recent llama.cpp releases.", suffix))
}

/// Download with resume. Only resumes if the server answers 206.
pub fn download_file(url: &str, dest: &Path, total: u64, tx: &mpsc::Sender<(u64, u64)>) -> Result<u64, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("ModelDock")
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let mut done: u64 = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    if total > 0 && done > total {
        let _ = fs::remove_file(dest);
        done = 0;
    }
    let mut fails = 0;
    loop {
        let mut req = client.get(url);
        if done > 0 {
            req = req.header("Range", format!("bytes={}-", done));
        }
        match req.send() {
            Ok(mut resp) => {
                let status = resp.status().as_u16();
                if done > 0 && status != 206 {
                    let _ = fs::remove_file(dest);
                    done = 0;
                    continue;
                }
                let mut file = match fs::OpenOptions::new().create(true).append(done > 0).write(true).open(dest) {
                    Ok(f) => f,
                    Err(e) => return Err(e.to_string()),
                };
                if done == 0 {
                    // fresh file: truncate any leftover
                    let _ = file.set_len(0);
                    let _ = file.seek(SeekFrom::Start(0));
                }
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    match resp.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if let Err(e) = file.write_all(&buf[..n]) {
                                return Err(e.to_string());
                            }
                            done += n as u64;
                            let _ = tx.send((done, total));
                        }
                        Err(e) => {
                            fails += 1;
                            if fails > 6 { return Err(e.to_string()); }
                            break;
                        }
                    }
                }
                if total > 0 && done < total {
                    fails += 1;
                    if fails > 6 {
                        return Err(format!("connection closed early ({}/{} bytes)", done, total));
                    }
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
                return Ok(done);
            }
            Err(e) => {
                fails += 1;
                if fails > 6 { return Err(e.to_string()); }
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

fn find_file_recursive(dir: &Path, name: &str) -> Option<PathBuf> {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.file_name().map(|n| n == name).unwrap_or(false) && p.is_file() {
                return Some(p);
            }
            if p.is_dir() {
                if let Some(f) = find_file_recursive(&p, name) {
                    return Some(f);
                }
            }
        }
    }
    None
}

/// Full engine install: find build -> download -> unzip -> copy into engine dir.
/// Runs on a worker thread. Progress goes through the channel.
pub fn install_engine(engine_dir: &Path, tx: &mpsc::Sender<(u64, u64)>, log_tx: &mpsc::Sender<String>) -> Result<String, String> {
    let _ = log_tx.send("Finding the latest build…".to_string());
    let asset = latest_engine_asset()?;
    fs::create_dir_all(engine_dir).map_err(|e| e.to_string())?;
    let dl = downloads_dir();
    fs::create_dir_all(&dl).map_err(|e| e.to_string())?;
    let zip_path = dl.join(&asset.filename);
    let _ = log_tx.send(format!("Downloading {} ({} MB)…", asset.filename, asset.size / 1048576));
    download_file(&asset.url, &zip_path, asset.size, tx).map_err(|e| e.to_string())?;
    let _ = log_tx.send("Download done. Unzipping…".to_string());
    let extract = dl.join("extract");
    let _ = fs::remove_dir_all(&extract);
    fs::create_dir_all(&extract).map_err(|e| e.to_string())?;
    {
        let file = fs::File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else { continue; };
            let target = extract.join(&rel);
            if entry.is_dir() {
                fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut out = fs::File::create(&target).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            }
        }
    }
    let Some(found) = find_file_recursive(&extract, "llama-server.exe") else {
        return Err("llama-server.exe not found inside the downloaded zip.".to_string());
    };
    if let Some(src_dir) = found.parent() {
        if let Ok(rd) = fs::read_dir(src_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() {
                    let dest = engine_dir.join(e.file_name());
                    fs::copy(&p, dest).map_err(|e| e.to_string())?;
                }
            }
        }
    }
    if !engine_dir.join("llama-server.exe").is_file() {
        return Err("Install failed: llama-server.exe missing after unzip.".to_string());
    }
    let _ = fs::remove_dir_all(&extract);
    let _ = fs::remove_file(&zip_path);
    let _ = log_tx.send(format!("[app] engine installed: {} -> {}", asset.tag, engine_dir.display()));
    Ok(asset.tag)
}

// ---------- server control ----------
pub struct Server {
    pub child: Option<Child>,
    pub started_at: Option<Instant>,
    pub status: String, // STOPPED | STARTING | RUNNING | ERROR
    pub status_text: String,
    pub loaded_models: Vec<String>,
}

impl Default for Server {
    fn default() -> Self {
        Server {
            child: None,
            started_at: None,
            status: "STOPPED".to_string(),
            status_text: "Ready. Pick a model, then press Start.".to_string(),
            loaded_models: Vec::new(),
        }
    }
}

impl Server {
    pub fn is_running(&mut self) -> bool {
        match &mut self.child {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    pub fn uptime_text(&self) -> String {
        if let Some(t) = self.started_at {
            let s = t.elapsed().as_secs();
            format!("{}:{:02}", s / 60, s % 60)
        } else {
            String::new()
        }
    }

    pub fn start(&mut self, s: &Settings, log_tx: mpsc::Sender<String>, ready_tx: mpsc::Sender<bool>) -> Result<(), String> {
        if self.is_running() {
            return Err("Server is already running.".to_string());
        }
        let engine_dir = PathBuf::from(s.engine.trim());
        let exe = engine_dir.join("llama-server.exe");
        if !exe.is_file() {
            let msg = format!("llama-server.exe not found at {}. Press Browse in Setup — llama.cpp engine and pick your install folder.", exe.display());
            self.status = "ERROR".to_string();
            self.status_text = msg.clone();
            return Err(msg);
        }
        let models_dir = PathBuf::from(s.models_folder.trim());
        let models = list_models(&models_dir);
        let mut model_name = s.model.trim().to_string();
        if model_name.is_empty() {
            if let Some(first) = models.first() {
                model_name = first.name.clone();
            }
        }
        if model_name.is_empty() {
            let msg = "No GGUF model found. Put a .gguf file in the models folder.".to_string();
            self.status = "ERROR".to_string();
            self.status_text = msg.clone();
            return Err(msg);
        }
        let model_path = models_dir.join(&model_name);
        if !model_path.is_file() {
            let msg = format!("Model file not found: {}", model_path.display());
            self.status = "ERROR".to_string();
            self.status_text = msg.clone();
            return Err(msg);
        }

        let mut cmd = Command::new(&exe);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.arg("-m").arg(&model_path)
            .arg("--host").arg("127.0.0.1")
            .arg("--port").arg(s.port.to_string())
            .arg("--alias").arg(LOCAL_MODEL_ID)
            .arg("-c").arg(s.context.to_string())
            .arg("-np").arg(s.parallel.to_string())
            .arg("--jinja")
            .current_dir(&engine_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if s.threads > 0 {
            cmd.arg("-t").arg(s.threads.to_string());
        }
        if s.gpu_layers > 0 {
            cmd.arg("-ngl").arg(s.gpu_layers.to_string());
        }
        if s.flash_attn == "on" || s.flash_attn == "off" {
            cmd.arg("--flash-attn").arg(&s.flash_attn);
        }
        let api_key = s.api_key.trim().to_string();
        if s.enforce_key && !api_key.is_empty() {
            cmd.arg("--api-key").arg(&api_key);
        }
        let cmd_text = format!("{} -m {} --host 127.0.0.1 --port {} --alias {} -c {} -np {} --jinja", exe.display(), model_path.display(), s.port, LOCAL_MODEL_ID, s.context, s.parallel);
        let _ = log_tx.send(format!("[app] START: {}", cmd_text));

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("Could not start llama-server: {}", e);
                self.status = "ERROR".to_string();
                self.status_text = msg.clone();
                return Err(msg);
            }
        };
        // Stream stdout+stderr lines into the log channel.
        if let Some(out) = child.stdout.take() {
            let tx = log_tx.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(out);
                for line in reader.lines().flatten() {
                    let _ = tx.send(line);
                }
            });
        }
        if let Some(err) = child.stderr.take() {
            let tx = log_tx.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(err);
                for line in reader.lines().flatten() {
                    let _ = tx.send(line);
                }
            });
        }
        self.child = Some(child);
        self.started_at = Some(Instant::now());
        self.status = "STARTING".to_string();
        self.status_text = format!("Booting {} on port {}...", model_name, s.port);
        self.loaded_models.clear();

        // Wait-ready thread: poll /v1/models for up to 180s.
        let port = s.port;
        let key = if s.enforce_key { api_key.clone() } else { String::new() };
        std::thread::spawn(move || {
            let url = format!("http://127.0.0.1:{}/v1/models", port);
            let deadline = Instant::now() + Duration::from_secs(180);
            while Instant::now() < deadline {
                match http_get_json(&url, if key.is_empty() { None } else { Some(&key) }, 2) {
                    Ok(_) => { let _ = ready_tx.send(true); return; }
                    Err(_) => std::thread::sleep(Duration::from_secs(1)),
                }
            }
            let _ = ready_tx.send(false);
        });
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.started_at = None;
        self.status = "STOPPED".to_string();
        self.status_text = "Server stopped.".to_string();
        self.loaded_models.clear();
    }

    /// Poll child exit. Returns true if it just died.
    pub fn poll_exit(&mut self) -> bool {
        if let Some(c) = &mut self.child {
            if let Ok(Some(_status)) = c.try_wait() {
                self.child = None;
                self.started_at = None;
                if self.status == "RUNNING" || self.status == "STARTING" {
                    self.status = "STOPPED".to_string();
                    self.status_text = "llama-server stopped. See Logs.".to_string();
                }
                return true;
            }
        }
        false
    }
}

// ---------- http helpers ----------
pub fn http_client(timeout_secs: u64) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent("ModelDock")
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| e.to_string())
}

pub fn http_get_json(url: &str, api_key: Option<&str>, timeout: u64) -> Result<serde_json::Value, String> {
    let client = http_client(timeout)?;
    let mut req = client.get(url);
    if let Some(k) = api_key {
        if !k.is_empty() {
            req = req.header("Authorization", format!("Bearer {}", k));
        }
    }
    let resp = req.send().map_err(|e| e.to_string())?;
    let resp = resp.error_for_status().map_err(|e| e.to_string())?;
    resp.json().map_err(|e| e.to_string())
}

pub fn model_ids(v: &serde_json::Value) -> Vec<String> {
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|arr| arr.iter().filter_map(|m| m.get("id").and_then(|x| x.as_str()).map(|x| x.to_string())).collect())
        .unwrap_or_default()
}

pub struct ConnInfo {
    pub url: String,
    pub key: String,
    pub model: String,
    pub ctx: u32,
}

pub fn connection(s: &Settings) -> ConnInfo {
    if s.mode == "remote" {
        return ConnInfo {
            url: s.remote_url.trim().trim_end_matches('/').to_string(),
            key: s.remote_key.trim().to_string(),
            model: s.remote_model.trim().to_string(),
            ctx: s.remote_context,
        };
    }
    let key = if s.enforce_key { s.api_key.trim().to_string() } else { "local".to_string() };
    ConnInfo {
        url: format!("http://127.0.0.1:{}/v1", s.port),
        key: if key.is_empty() { "local".to_string() } else { key },
        model: LOCAL_MODEL_ID.to_string(),
        ctx: s.context,
    }
}

pub fn test_api(s: &Settings) -> Result<Vec<String>, String> {
    let key = if s.enforce_key { s.api_key.trim().to_string() } else { String::new() };
    let url = format!("http://127.0.0.1:{}/v1/models", s.port);
    let v = http_get_json(&url, if key.is_empty() { None } else { Some(&key) }, 6)?;
    Ok(model_ids(&v))
}

pub fn test_remote(s: &Settings) -> Result<String, String> {
    let base = s.remote_url.trim().trim_end_matches('/');
    if !(base.starts_with("http://") || base.starts_with("https://")) {
        return Err("Enter a valid Base URL (https://.../v1).".to_string());
    }
    let key = s.remote_key.trim().to_string();
    let v = http_get_json(&format!("{}/models", base), if key.is_empty() { None } else { Some(&key) }, 10)?;
    let mut ids = model_ids(&v);
    ids.truncate(8);
    if ids.is_empty() { Ok("connected".to_string()) } else { Ok(ids.join(", ")) }
}

pub fn chat(s: &Settings, prompt: &str) -> Result<(String, f64), String> {
    let c = connection(s);
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("Type a message first.".to_string());
    }
    if !(c.url.starts_with("http://") || c.url.starts_with("https://")) {
        return Err("No valid API URL. Set port or remote URL first.".to_string());
    }
    let payload = serde_json::json!({
        "model": if c.model.is_empty() { LOCAL_MODEL_ID } else { &c.model },
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": 512,
        "temperature": 0.7,
    });
    let client = http_client(180)?;
    let mut req = client.post(format!("{}/chat/completions", c.url)).json(&payload);
    if !c.key.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", c.key));
    }
    let t0 = Instant::now();
    let resp = req.send().map_err(|e| e.to_string())?;
    let status = resp.status();
    let text_body = resp.text().map_err(|e| e.to_string())?;
    if !status.is_success() {
        let detail: String = text_body.chars().take(500).collect();
        return Err(format!("HTTP {}: {}", status.as_u16(), if detail.is_empty() { status.to_string() } else { detail }));
    }
    let v: serde_json::Value = serde_json::from_str(&text_body).map_err(|e| e.to_string())?;
    let reply = v.pointer("/choices/0/message/content")
        .and_then(|x| x.as_str())
        .map(|x| x.to_string())
        .unwrap_or_else(|| text_body.chars().take(2000).collect());
    Ok((reply, (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0))
}

pub fn append_log(line: &str) {
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log_file()) {
        let _ = writeln!(f, "{}", line);
    }
}
