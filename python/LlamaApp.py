#!/usr/bin/env python3
"""
ModelDock - a full Python desktop app (Tkinter). No browser window.

It manages llama-server.exe on this PC:
- Start / Stop the server
- Pick a .gguf model from the models folder
- Show the 4 ready-to-paste values (API URL, API key, Model ID, Context)
- One-click tests: Test API, Chat test
- Settings dialog: folders, port, context, key, remote profiles
- Live logs view
- Tray-style close: closing the window stops the server

Futuristic Matrix GUI: neon green on deep black-green. Bright text on dark only.
Engine download is a guarded button on the Setup Engine tab (asks first, shows progress).
No model download exists. Nothing downloads until the user presses a button.
Root app in C:\\AI is not used. This app uses only files next to itself.
"""
import json
import os
import queue
import secrets
import shutil
import subprocess
import sys
import zipfile
import threading
import time
import tkinter as tk
from pathlib import Path
from tkinter import filedialog, messagebox, ttk


def _apply_matrix_ttk(root):
    """ttk needs a live Tk root. Call once, right after the main window is made."""
    style = ttk.Style(root)
    try:
        style.theme_use("clam")
    except tk.TclError:
        pass
    style.configure("TProgressbar", troughcolor="#050706", bordercolor="#24352b",
                    background="#17a85e", lightcolor="#2fe08a", darkcolor="#17a85e",
                    thickness=12)
    style.configure("TCombobox", fieldbackground="#050706", foreground="#e8ece9",
                    background="#1b2420", bordercolor="#24352b", lightcolor="#1b2420",
                    darkcolor="#1b2420", arrowcolor="#2fe08a", padding=3)
    style.map("TCombobox", fieldbackground=[("readonly", "#050706"), ("!disabled", "#050706")],
              foreground=[("readonly", "#e8ece9"), ("!disabled", "#e8ece9")],
              selectbackground=[("readonly", "#050706")], selectforeground=[("readonly", "#e8ece9")])
    style.configure("TCheckbutton", background="#060807", foreground="#9aa79e",
                    font=("Segoe UI", 10))
    style.map("TCheckbutton", background=[("active", "#060807")],
              foreground=[("active", "#e8ece9")])
    style.configure("TScrollbar", background="#1b2420", troughcolor="#050706",
                    bordercolor="#24352b", lightcolor="#1b2420", darkcolor="#1b2420",
                    arrowcolor="#2fe08a")
    style.configure("Treeview", background="#050706", fieldbackground="#050706",
                    foreground="#e8ece9", bordercolor="#24352b")
    style.configure("TLabelframe", background="#060807", foreground="#e8ece9")
    style.configure("TLabelframe.Label", background="#060807", foreground="#e8ece9")
    style.configure("TRadiobutton", background="#060807", foreground="#9aa79e")
    style.map("TRadiobutton", background=[("active", "#060807")], foreground=[("active", "#e8ece9")])
    style.configure("TButton", background="#1b2420", foreground="#e8ece9",
                    bordercolor="#24352b", lightcolor="#1b2420", darkcolor="#1b2420")
    style.map("TButton", background=[("active", "#232f29")], foreground=[("active", "#e8ece9")])
    style.configure("TEntry", fieldbackground="#050706", foreground="#e8ece9",
                    bordercolor="#24352b", lightcolor="#050706", darkcolor="#050706")
    style.configure("TFrame", background="#060807")
    style.configure("TLabel", background="#060807", foreground="#e8ece9")
    # Dark popdown list for comboboxes (Windows white list is unreadable here).
    try:
        root.option_add("*TCombobox*Listbox.background", "#050706")
        root.option_add("*TCombobox*Listbox.foreground", "#e8ece9")
        root.option_add("*TCombobox*Listbox.selectBackground", "#14241b")
        root.option_add("*TCombobox*Listbox.selectForeground", "#2fe08a")
        root.option_add("*TCombobox*Listbox.font", "Segoe UI 10")
        # Every ttk widget in every window must be dark. No white boxes.
        root.option_add("*background", "#060807")
        root.option_add("*foreground", "#e8ece9")
        root.option_add("*selectBackground", "#14241b")
        root.option_add("*selectForeground", "#2fe08a")
        root.option_add("*insertBackground", "#2fe08a")
        root.option_add("*Listbox.background", "#050706")
        root.option_add("*Listbox.foreground", "#e8ece9")
        root.option_add("*Listbox.selectBackground", "#14241b")
        root.option_add("*Listbox.selectForeground", "#2fe08a")
        root.option_add("*Text.background", "#050706")
        root.option_add("*Text.foreground", "#e8ece9")
        root.option_add("*Entry.background", "#050706")
        root.option_add("*Entry.foreground", "#e8ece9")
    except tk.TclError:
        pass
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen


def _app_dir():
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parent


APP_DIR = _app_dir()
SETTINGS_FILE = APP_DIR / "settings.json"
PROFILES_FILE = APP_DIR / "api_profiles.json"
LOG_FILE = APP_DIR / "llama-server.log"
LOCAL_MODEL_ID = "local-model"


def safe_int(value, default, lo, hi):
    try:
        n = int(value)
    except (TypeError, ValueError):
        return default
    return max(lo, min(hi, n))


def default_settings():
    # Portable default: engine and models sit in folders next to the app/exe.
    # The app creates these folders on first run. User can change them in Setup.
    return {
        "engine": str(APP_DIR / "llama.cpp"),
        "models_folder": str(APP_DIR / "models"),
        "model": "",
        "port": 8080,
        "context": 16384,
        "threads": max(1, (os.cpu_count() or 4) - 1),
        "parallel": 1,
        "gpu_layers": 0,
        "flash_attn": "auto",
        "api_key": "sk-local-" + secrets.token_urlsafe(24),
        "enforce_key": True,
        "mode": "local",
        "remote_name": "My Remote API",
        "remote_model": "gpt-4o",
        "remote_url": "https://api.openai.com/v1",
        "remote_key": "",
        "remote_context": 128000,
        "remote_output": 8192,
    }


def load_json(path, fallback):
    try:
        if path.exists():
            data = json.loads(path.read_text(encoding="utf-8"))
            if isinstance(data, dict):
                return data
    except Exception:
        pass
    return fallback


class Core:
    """All server work. No Tk code here, so it is easy to test."""

    def __init__(self):
        self.settings = default_settings()
        saved = load_json(SETTINGS_FILE, {})
        self.settings.update({k: v for k, v in saved.items() if k in self.settings})
        # Empty saved folder means: use the default folder next to the app.
        for _key, _name in (("engine", "llama.cpp"), ("models_folder", "models")):
            if not str(self.settings.get(_key) or "").strip():
                self.settings[_key] = str(APP_DIR / _name)
        # Create the default folders if they do not exist yet.
        for _key in ("engine", "models_folder"):
            try:
                Path(str(self.settings[_key])).mkdir(parents=True, exist_ok=True)
            except Exception:
                pass
        try:
            (APP_DIR / "downloads").mkdir(parents=True, exist_ok=True)
        except Exception:
            pass
        self.save_settings()
        self.profiles = load_json(PROFILES_FILE, {})
        self.process = None
        self.started_at = None
        self.status = "STOPPED"
        self.status_text = "Ready. Pick a model, then press Start."
        self.loaded_models = []
        self.log_queue = queue.Queue()

    # -- paths -----------------------------------------------------
    @property
    def engine_dir(self):
        v = str(self.settings.get("engine") or "").strip()
        return Path(v) if v else (APP_DIR / "llama.cpp")

    @property
    def models_dir(self):
        v = str(self.settings.get("models_folder") or "").strip()
        return Path(v) if v else (APP_DIR / "models")

    def exe_path(self):
        d = self.engine_dir
        return (d / "llama-server.exe") if d else Path("llama-server.exe")

    def engine_installed(self):
        return self.exe_path().is_file()

    # -- settings --------------------------------------------------
    def save_settings(self):
        try:
            SETTINGS_FILE.write_text(json.dumps(self.settings, indent=2), encoding="utf-8")
        except Exception:
            pass

    def save_profiles(self):
        try:
            PROFILES_FILE.write_text(json.dumps(self.profiles, indent=2), encoding="utf-8")
        except Exception:
            pass

    def merge(self, data):
        if isinstance(data, dict):
            for k in list(self.settings.keys()):
                if k in data:
                    self.settings[k] = data[k]
        s = self.settings
        s["port"] = safe_int(s.get("port"), 8080, 1, 65535)
        s["context"] = safe_int(s.get("context"), 16384, 512, 1048576)
        s["threads"] = safe_int(s.get("threads"), 0, 0, 256)
        s["parallel"] = safe_int(s.get("parallel"), 1, 1, 16)
        s["gpu_layers"] = safe_int(s.get("gpu_layers"), 0, 0, 999)
        s["remote_context"] = safe_int(s.get("remote_context"), 128000, 512, 4000000)
        s["remote_output"] = safe_int(s.get("remote_output"), 8192, 128, 1000000)
        if s.get("mode") not in ("local", "remote"):
            s["mode"] = "local"
        if s.get("flash_attn") not in ("auto", "on", "off"):
            s["flash_attn"] = "auto"
        self.save_settings()

    # -- models ----------------------------------------------------
    def list_models(self):
        out = []
        try:
            if self.models_dir is not None and self.models_dir.is_dir():
                for f in sorted(self.models_dir.glob("*.gguf"), key=lambda x: x.name.lower()):
                    try:
                        size = f.stat().st_size
                    except OSError:
                        size = 0
                    out.append({"name": f.name, "size_bytes": size})
        except Exception:
            pass
        return out

    def warnings(self):
        w = []
        if self.engine_dir is None:
            w.append("No engine folder chosen. Open Setup — llama.cpp engine and press Browse.")
        elif not self.engine_installed():
            w.append(f"Engine not found: {self.exe_path()}. Use Browse to pick your llama.cpp folder.")
        if self.models_dir is None:
            w.append("No models folder chosen. Open Setup — Models and press Browse.")
        elif not self.models_dir.is_dir():
            w.append(f"Models folder not found: {self.models_dir}. Use Browse to pick it.")
        elif not self.list_models():
            w.append("No .gguf models in the models folder.")
        return w

    # -- connection ------------------------------------------------
    def connection(self):
        s = self.settings
        if s.get("mode") == "remote":
            return {
                "url": str(s.get("remote_url") or "").strip().rstrip("/"),
                "key": str(s.get("remote_key") or "").strip(),
                "model": str(s.get("remote_model") or "").strip(),
                "ctx": safe_int(s.get("remote_context"), 128000, 512, 4000000),
            }
        ctx = safe_int(s.get("context"), 16384, 512, 4000000)
        key = str(s.get("api_key") or "").strip() if s.get("enforce_key") else "local"
        return {
            "url": f"http://127.0.0.1:{safe_int(s.get('port'), 8080, 1, 65535)}/v1",
            "key": key or "local",
            "model": LOCAL_MODEL_ID,
            "ctx": ctx,
        }

    # -- logs ------------------------------------------------------
    def log(self, line):
        line = str(line).rstrip("\r\n")
        self.log_queue.put(line)
        try:
            with open(LOG_FILE, "a", encoding="utf-8", errors="replace") as fh:
                fh.write(line + "\n")
        except Exception:
            pass

    def set_status(self, text, status=None):
        self.status_text = text
        if status:
            self.status = status

    # -- server ----------------------------------------------------
    def is_running(self):
        return self.process is not None and self.process.poll() is None

    def uptime_text(self):
        if self.is_running() and self.started_at:
            secs = int(time.time() - self.started_at)
            return f"{secs // 60}:{secs % 60:02d}"
        return ""

    def start(self):
        if self.is_running():
            return {"ok": False, "error": "Server is already running."}
        s = self.settings
        exe = self.exe_path()
        if self.engine_dir is None:
            msg = "No engine folder chosen. Open Setup — llama.cpp engine and press Browse to pick your folder."
            self.set_status(msg, "ERROR")
            return {"ok": False, "error": msg}
        if not exe.is_file():
            msg = f"llama-server.exe not found at {exe}. Press Browse in Setup — llama.cpp engine and pick your install folder."
            self.set_status(msg, "ERROR")
            return {"ok": False, "error": msg}
        if self.models_dir is None:
            msg = "No models folder chosen. Open Setup — Models and press Browse to pick your folder."
            self.set_status(msg, "ERROR")
            return {"ok": False, "error": msg}
        model_name = str(s.get("model") or "").strip()
        models = self.list_models()
        if not model_name and models:
            model_name = models[0]["name"]
            s["model"] = model_name
        if not model_name:
            msg = "No GGUF model found. Put a .gguf file in the models folder."
            self.set_status(msg, "ERROR")
            return {"ok": False, "error": msg}
        model_path = self.models_dir / model_name
        if not model_path.is_file():
            msg = f"Model file not found: {model_path}"
            self.set_status(msg, "ERROR")
            return {"ok": False, "error": msg}
        port = safe_int(s.get("port"), 8080, 1, 65535)
        context = safe_int(s.get("context"), 16384, 512, 1048576)
        threads = safe_int(s.get("threads"), 0, 0, 256)
        parallel = safe_int(s.get("parallel"), 1, 1, 16)
        gpu = safe_int(s.get("gpu_layers"), 0, 0, 999)
        cmd = [str(exe), "-m", str(model_path), "--host", "127.0.0.1", "--port", str(port),
               "--alias", LOCAL_MODEL_ID, "-c", str(context), "-np", str(parallel), "--jinja"]
        if threads > 0:
            cmd += ["-t", str(threads)]
        if gpu > 0:
            cmd += ["-ngl", str(gpu)]
        fa = str(s.get("flash_attn") or "auto")
        if fa in ("on", "off"):
            cmd += ["--flash-attn", fa]
        api_key = str(s.get("api_key") or "").strip()
        if s.get("enforce_key") and api_key:
            cmd += ["--api-key", api_key]
        self.log(f"[app] START: {' '.join(cmd)}")
        try:
            flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
            proc = subprocess.Popen(cmd, cwd=str(exe.parent), stdout=subprocess.PIPE,
                                    stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                                    errors="replace", creationflags=flags)
        except Exception as exc:
            msg = f"Could not start llama-server: {exc}"
            self.set_status(msg, "ERROR")
            return {"ok": False, "error": msg}
        self.process = proc
        self.started_at = time.time()
        self.status = "STARTING"
        self.status_text = f"Booting {model_name} on port {port}..."
        self.loaded_models = []
        threading.Thread(target=self._stream, args=(proc,), daemon=True).start()
        threading.Thread(target=self._wait_ready, args=(proc, port, api_key), daemon=True).start()
        self.save_settings()
        return {"ok": True}

    def _stream(self, proc):
        try:
            if proc.stdout:
                for line in iter(proc.stdout.readline, ""):
                    self.log(line)
        except Exception as exc:
            self.log(f"[app] log stream ended: {exc}")

    def _wait_ready(self, proc, port, api_key):
        url = f"http://127.0.0.1:{port}/v1/models"
        key = api_key if self.settings.get("enforce_key") else None
        deadline = time.time() + 180
        while time.time() < deadline:
            if proc.poll() is not None:
                self.set_status(f"llama-server stopped (exit code {proc.returncode}). See Logs.", "STOPPED")
                return
            try:
                data = self._get_json(url, api_key=key, timeout=2)
                self.loaded_models = [m.get("id", "?") for m in data.get("data", [])]
                self.status = "RUNNING"
                self.status_text = "Server online. Models: " + (", ".join(self.loaded_models) or "-")
                return
            except Exception:
                time.sleep(1)
        self.set_status("Startup timed out after 180s. Check Logs.", "STOPPED")

    def stop(self):
        proc = self.process
        if proc and proc.poll() is None:
            try:
                proc.terminate()
                try:
                    proc.wait(timeout=6)
                except subprocess.TimeoutExpired:
                    proc.kill()
            except Exception:
                pass
            self.set_status("Server stopped.", "STOPPED")
            return {"ok": True}
        self.set_status("No server is running.", "STOPPED")
        return {"ok": True}

    # -- http helpers ----------------------------------------------
    @staticmethod
    def _get_json(url, api_key=None, timeout=5):
        headers = {"User-Agent": "ModelDock"}
        if api_key:
            headers["Authorization"] = "Bearer " + str(api_key)
        req = Request(url, headers=headers)
        with urlopen(req, timeout=timeout) as resp:
            return json.loads(resp.read().decode("utf-8", errors="replace"))

    def test_api(self):
        p = safe_int(self.settings.get("port"), 8080, 1, 65535)
        key = str(self.settings.get("api_key") or "").strip() if self.settings.get("enforce_key") else None
        try:
            data = self._get_json(f"http://127.0.0.1:{p}/v1/models", api_key=key, timeout=6)
            return {"ok": True, "models": [m.get("id", "?") for m in data.get("data", [])]}
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

    def test_remote(self):
        base = str(self.settings.get("remote_url") or "").strip().rstrip("/")
        if not base.startswith(("http://", "https://")):
            return {"ok": False, "error": "Enter a valid Base URL (https://.../v1)."}
        key = str(self.settings.get("remote_key") or "").strip() or None
        try:
            data = self._get_json(base + "/models", api_key=key, timeout=10)
            ids = [m.get("id", "?") for m in data.get("data", [])][:8]
            return {"ok": True, "detail": ", ".join(ids) or "connected"}
        except HTTPError as exc:
            return {"ok": False, "error": f"HTTP {exc.code}: {exc.reason}"}
        except URLError as exc:
            return {"ok": False, "error": f"Network error: {exc.reason}"}
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

    def chat(self, prompt):
        c = self.connection()
        prompt = str(prompt or "").strip()
        if not prompt:
            return {"ok": False, "error": "Type a message first."}
        if not c["url"].startswith(("http://", "https://")):
            return {"ok": False, "error": "No valid API URL. Set port or remote URL first."}
        payload = {"model": c["model"] or LOCAL_MODEL_ID,
                   "messages": [{"role": "user", "content": prompt}],
                   "max_tokens": 512, "temperature": 0.7}
        body = json.dumps(payload).encode("utf-8")
        headers = {"Content-Type": "application/json", "User-Agent": "ModelDock"}
        if c["key"]:
            headers["Authorization"] = "Bearer " + c["key"]
        req = Request(c["url"] + "/chat/completions", data=body, headers=headers, method="POST")
        t0 = time.time()
        try:
            with urlopen(req, timeout=180) as resp:
                data = json.loads(resp.read().decode("utf-8", errors="replace"))
            text = ""
            try:
                text = data["choices"][0]["message"]["content"] or ""
            except Exception:
                text = json.dumps(data)[:2000]
            return {"ok": True, "reply": text, "seconds": round(time.time() - t0, 2)}
        except HTTPError as exc:
            try:
                detail = exc.read().decode("utf-8", errors="replace")[:500]
            except Exception:
                detail = exc.reason or ""
            return {"ok": False, "error": f"HTTP {exc.code}: {detail or exc.reason}"}
        except Exception as exc:
            return {"ok": False, "error": str(exc)}


# Futuristic Matrix, professional: black panels, soft white text, green glow accents only.
# Matrix means digital glow and grid lines, not green text on everything.
# Buttons are STRONG: thick border (rounded pill look), bright fill, bold text.
BG = "#060807"
PANEL = "#0e1210"
PANEL2 = "#0a0d0b"
INSET = "#050706"
LINE = "#24352b"
GRID = "#18241d"
NEON = "#2fe08a"
NEON2 = "#e8ece9"
CYAN = NEON
DIM = "#9aa79e"
MUTED = DIM
TEXT = NEON2
INK = "#04140a"
SIDE = "#090c0a"
SIDETX = NEON2
SELD = "#14241b"
BTN = "#1b2420"
BTNTX = NEON2
BTNBRD = "#3a4a41"
GO = "#17a85e"
GODEEP = "#0d7a42"
STOPC = "#b3352c"
ACC = "#1b2420"
ACCB = "#1b2420"
WARN = "#e8b34b"
ERRT = "#ff7a72"
OKC = GO
ERRC = STOPC
CARD = PANEL
PAPER = PANEL
PAPER2 = BTN
SOFTINK = DIM
GOLD = GRID
LINEP = LINE

def fmt_size(b):
    if not b:
        return ""
    units = ["B", "KB", "MB", "GB"]
    i = 0
    b = float(b)
    while b >= 1024 and i < 3:
        b /= 1024
        i += 1
    return f"{b:.1f} {units[i]}"


class SettingsDialog(tk.Toplevel):
    def __init__(self, parent, core, on_save):
        super().__init__(parent)
        self.title("Settings")
        self.configure(bg=INSET)
        self.geometry("760x640")
        self.minsize(640, 520)
        self.resizable(True, True)
        self.core = core
        self.on_save = on_save
        s = core.settings
        self.vars = {}
        outer = tk.Frame(self, bg=BG)
        outer.pack(fill="both", expand=True, padx=12, pady=10)

        self._section(outer, "Folders")
        self._path_row(outer, "engine", "llama.cpp folder", s.get("engine", ""))
        self._path_row(outer, "models_folder", "GGUF models folder", s.get("models_folder", ""))

        self._section(outer, "Runtime")
        grid = tk.Frame(outer, bg=BG)
        grid.pack(fill="x", pady=(0, 8))
        self._num(grid, "port", "Port", s.get("port"), 0, 0)
        self._num(grid, "context", "Context (tokens)", s.get("context"), 0, 1)
        self._num(grid, "parallel", "Parallel slots", s.get("parallel"), 0, 2)
        self._num(grid, "threads", "CPU threads (0=auto)", s.get("threads"), 1, 0)
        self._num(grid, "gpu_layers", "GPU layers (0=CPU)", s.get("gpu_layers"), 1, 1)
        self._combo(grid, "flash_attn", "Flash attention", ["auto", "on", "off"], s.get("flash_attn", "auto"), 1, 2)
        for _c in range(3):
            grid.columnconfigure(_c, weight=1, uniform="settings")
        row = tk.Frame(outer, bg=BG)
        row.pack(fill="x", pady=(0, 4))
        for label, preset in (("Fast", "fast"), ("Balanced", "bal"), ("Max context", "max")):
            tk.Button(row, text=label, bg=BTN, fg=NEON2, relief="flat", padx=10, pady=4,
                      command=lambda p=preset: self._preset(p)).pack(side="left", padx=(0, 6))

        self._section(outer, "Local API key")
        krow = tk.Frame(outer, bg=BG)
        krow.pack(fill="x", pady=(0, 4))
        self.vars["api_key"] = tk.StringVar(value=str(s.get("api_key", "")))
        self.key_entry = tk.Entry(krow, textvariable=self.vars["api_key"], show="*", width=42,
                                  bg=INSET, fg=NEON2, insertbackground=NEON, relief="flat")
        self.key_entry.pack(side="left", fill="x", expand=True)
        tk.Button(krow, text="Show", bg=BTN, fg=NEON2, relief="flat", padx=8,
                  command=self._toggle_key).pack(side="left", padx=(6, 0))
        tk.Button(krow, text="New", bg=BTN, fg=NEON2, relief="flat", padx=8,
                  command=self._new_key).pack(side="left", padx=(6, 0))
        self.vars["enforce_key"] = tk.BooleanVar(value=bool(s.get("enforce_key")))
        tk.Checkbutton(outer, text="Require this key on llama-server (--api-key)",
                       variable=self.vars["enforce_key"], bg=BG, fg=DIM,
                       selectcolor=BG, activebackground=BG, anchor="w").pack(fill="x", pady=(0, 8))

        self._section(outer, "Connection mode")
        self.vars["mode"] = tk.StringVar(value=str(s.get("mode", "local")))
        mode_row = tk.Frame(outer, bg=BG)
        mode_row.pack(fill="x", pady=(0, 6))
        ttk.Combobox(mode_row, textvariable=self.vars["mode"],
                     values=("local", "remote"), state="readonly", width=18).pack(side="left")
        self.vars["mode"].trace_add("write", lambda *_a: self._mode_changed())
        self.remote_frame = tk.Frame(outer, bg=BG)
        rgrid = tk.Frame(self.remote_frame, bg=BG)
        rgrid.pack(fill="x")
        self._text(rgrid, "remote_name", "Provider name", s.get("remote_name", ""), 0, 0)
        self._text(rgrid, "remote_model", "Remote model ID", s.get("remote_model", ""), 0, 1)
        self._text(rgrid, "remote_url", "Base URL", s.get("remote_url", ""), 1, 0)
        self._text(rgrid, "remote_key", "Remote API key", s.get("remote_key", ""), 1, 1, secret=True)
        self._num(rgrid, "remote_context", "Max context", s.get("remote_context"), 2, 0)
        self._num(rgrid, "remote_output", "Max output", s.get("remote_output"), 2, 1)
        prow = tk.Frame(self.remote_frame, bg=BG)
        prow.pack(fill="x", pady=(8, 0))
        self.profile_name = tk.StringVar()
        tk.Entry(prow, textvariable=self.profile_name, width=18, bg=INSET, fg=NEON2,
                 insertbackground=NEON, relief="flat").pack(side="left")
        tk.Button(prow, text="Save profile", bg=BTN, fg=NEON2, relief="flat", padx=8,
                  command=self._save_profile).pack(side="left", padx=(6, 0))
        self.profile_box = ttk.Combobox(prow, state="readonly", width=18)
        self.profile_box.pack(side="left", padx=(6, 0))
        self._refresh_profiles()
        tk.Button(prow, text="Load", bg=BTN, fg=NEON2, relief="flat", padx=8,
                  command=self._load_profile).pack(side="left", padx=(6, 0))
        tk.Button(prow, text="Test remote", bg=BTN, fg=NEON2, relief="flat", padx=8,
                  command=self._test_remote).pack(side="left", padx=(6, 0))
        self.remote_frame.pack(fill="x", pady=(0, 8))
        self._mode_changed(show=False)

        foot = tk.Frame(outer, bg=BG)
        foot.pack(fill="x", pady=(4, 0))
        tk.Label(foot, text="Restart the server after you change port, context, or key.",
                 bg=BG, fg=DIM, font=("Segoe UI", 9)).pack(side="left")
        tk.Button(foot, text="Save", bg=GO, fg=INK, relief="solid", bd=2,
                  highlightbackground=GO, font=("Segoe UI", 11, "bold"), padx=20, pady=8,
                  command=self._save).pack(side="right")
        tk.Button(foot, text="Cancel", bg=BTN, fg=NEON2, relief="flat", padx=14, pady=6,
                  command=self.destroy).pack(side="right", padx=(0, 8))
        self.transient(parent)
        self.grab_set()
        self.protocol("WM_DELETE_WINDOW", self.destroy)
        self.lift()
        self.focus_force()

    # -- build helpers --
    def _section(self, parent, title):
        tk.Label(parent, text=title, bg=BG, fg=NEON2, font=("Segoe UI", 11, "bold"), anchor="w").pack(fill="x", pady=(8, 4))

    def _path_row(self, parent, key, label, value):
        tk.Label(parent, text=label, bg=BG, fg=DIM, font=("Segoe UI", 9), anchor="w").pack(fill="x")
        row = tk.Frame(parent, bg=BG)
        row.pack(fill="x", pady=(0, 6))
        self.vars[key] = tk.StringVar(value=str(value))
        tk.Entry(row, textvariable=self.vars[key], bg=INSET, fg=NEON2, insertbackground=NEON,
                 relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1).pack(side="left", fill="x", expand=True, ipady=4)
        tk.Button(row, text="Browse...", bg=BTN, fg=NEON2, relief="flat", padx=10,
                  command=lambda k=key: self._browse(k)).pack(side="left", padx=(6, 0))

    def _num(self, parent, key, label, value, row, col):
        cell = tk.Frame(parent, bg=BG)
        cell.grid(row=row, column=col, sticky="ew", padx=(0, 8), pady=(0, 4))
        tk.Label(cell, text=label, bg=BG, fg=DIM, font=("Segoe UI", 9), anchor="w").pack(fill="x")
        self.vars[key] = tk.StringVar(value="" if value is None else str(value))
        tk.Entry(cell, textvariable=self.vars[key], bg=INSET, fg=NEON2, insertbackground=NEON,
                 relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1).pack(fill="x")

    def _text(self, parent, key, label, value, row, col, secret=False):
        cell = tk.Frame(parent, bg=BG)
        cell.grid(row=row, column=col, sticky="ew", padx=(0, 8), pady=(0, 4))
        tk.Label(cell, text=label, bg=BG, fg=DIM, font=("Segoe UI", 9), anchor="w").pack(fill="x")
        self.vars[key] = tk.StringVar(value=str(value or ""))
        tk.Entry(cell, textvariable=self.vars[key], show="*" if secret else "", bg=INSET,
                 fg=NEON2, insertbackground=NEON, relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1).pack(fill="x")

    def _combo(self, parent, key, label, values, value, row, col):
        cell = tk.Frame(parent, bg=BG)
        cell.grid(row=row, column=col, sticky="ew", padx=(0, 8), pady=(0, 4))
        tk.Label(cell, text=label, bg=BG, fg=DIM, font=("Segoe UI", 9), anchor="w").pack(fill="x")
        self.vars[key] = tk.StringVar(value=str(value or values[0]))
        _cb = ttk.Combobox(cell, textvariable=self.vars[key], values=values, state="readonly")
        _cb.configure(style="TCombobox")
        _cb.pack(fill="x", ipady=3)

    # -- actions --
    def _browse(self, key):
        start = self.vars[key].get() or str(APP_DIR)
        chosen = filedialog.askdirectory(parent=self, title="Choose folder", initialdir=start)
        if chosen:
            self.vars[key].set(chosen)

    def _preset(self, name):
        if name == "fast":
            self.vars["context"].set("8192"); self.vars["parallel"].set("2"); self.vars["threads"].set("0")
        elif name == "bal":
            self.vars["context"].set("16384"); self.vars["parallel"].set("1")
        else:
            self.vars["context"].set("32768"); self.vars["parallel"].set("1")

    def _toggle_key(self):
        self.key_entry.configure(show="" if self.key_entry.cget("show") else "*")

    def _new_key(self):
        self.vars["api_key"].set("sk-local-" + secrets.token_urlsafe(24))

    def _mode_changed(self, show=True):
        if self.vars["mode"].get() == "remote":
            self.remote_frame.pack(fill="x", pady=(0, 8))
        else:
            self.remote_frame.pack_forget()

    def _refresh_profiles(self):
        self.profile_box["values"] = ["(no profiles)"] if not self.core.profiles else list(self.core.profiles.keys())

    def _save_profile(self):
        name = (self.profile_name.get() or self.vars["remote_name"].get()).strip()
        if not name:
            messagebox.showwarning("ModelDock", "Enter a profile name first.", parent=self)
            return
        self.core.profiles[name] = {
            "model": self.vars["remote_model"].get().strip(),
            "url": self.vars["remote_url"].get().strip(),
            "key": self.vars["remote_key"].get().strip(),
            "context": self.vars["remote_context"].get().strip(),
            "output": self.vars["remote_output"].get().strip(),
        }
        self.core.save_profiles()
        self._refresh_profiles()
        self.profile_box.set(name)

    def _load_profile(self):
        name = self.profile_box.get()
        prof = self.core.profiles.get(name)
        if not prof:
            messagebox.showwarning("ModelDock", "Pick a saved profile first.", parent=self)
            return
        self.vars["remote_name"].set(name)
        self.vars["remote_model"].set(str(prof.get("model", "")))
        self.vars["remote_url"].set(str(prof.get("url", "")))
        self.vars["remote_key"].set(str(prof.get("key", "")))
        self.vars["remote_context"].set(str(prof.get("context", "128000")))
        self.vars["remote_output"].set(str(prof.get("output", "8192")))
        self.vars["mode"].set("remote")
        self._mode_changed()

    def _test_remote(self):
        data = self._collect()
        self.core.merge(data)
        r = self.core.test_remote()
        if r["ok"]:
            messagebox.showinfo("ModelDock", "Remote OK: " + r.get("detail", ""), parent=self)
        else:
            messagebox.showerror("ModelDock", "Remote failed: " + r.get("error", ""), parent=self)

    def _collect(self):
        def num(key, d):
            try:
                return int(float(str(self.vars[key].get()).strip()))
            except Exception:
                return d
        return {
            "engine": self.vars["engine"].get().strip(),
            "models_folder": self.vars["models_folder"].get().strip(),
            "port": num("port", 8080), "context": num("context", 16384),
            "parallel": num("parallel", 1), "threads": num("threads", 0),
            "gpu_layers": num("gpu_layers", 0), "flash_attn": self.vars["flash_attn"].get(),
            "api_key": self.vars["api_key"].get().strip(),
            "enforce_key": bool(self.vars["enforce_key"].get()),
            "mode": self.vars["mode"].get(),
            "remote_name": self.vars["remote_name"].get().strip(),
            "remote_model": self.vars["remote_model"].get().strip(),
            "remote_url": self.vars["remote_url"].get().strip(),
            "remote_key": self.vars["remote_key"].get().strip(),
            "remote_context": num("remote_context", 128000),
            "remote_output": num("remote_output", 8192),
        }

    def _save(self):
        self.core.merge(self._collect())
        if self.on_save:
            self.on_save()
        self.destroy()


class App(tk.Tk):
    def __init__(self):
        super().__init__()
        _apply_matrix_ttk(self)
        self.title("ModelDock - Local AI Control Center")
        self.geometry("1060x680")
        self.minsize(820, 520)
        self.configure(bg=INSET)
        self.core = Core()
        self.reveal_key = False
        self._build()
        self.refresh_all()
        self.protocol("WM_DELETE_WINDOW", self._close)
        self.after(400, self._tick)

    # -- layout --
    def _build(self):
        side = tk.Frame(self, bg=SIDE, width=224, highlightbackground=GOLD, highlightthickness=1)
        side.pack(side="left", fill="y")
        side.pack_propagate(False)
        tk.Label(side, text="🧠 ModelDock", bg=SIDE, fg=NEON2, font=("Segoe UI", 18, "bold"), anchor="w").pack(fill="x", padx=16, pady=(16, 2))
        tk.Label(side, text="Control Center · llama.cpp", bg=SIDE, fg="#8fd9a8", font=("Segoe UI", 10), anchor="w").pack(fill="x", padx=16, pady=(0, 4))
        tk.Frame(side, bg=GOLD, height=2).pack(fill="x", padx=16, pady=(4, 8))
        self.nav_buttons = {}
        tk.Label(side, text="RUN", bg=SIDE, fg="#8fd9a8", font=("Segoe UI", 9, "bold"), anchor="w").pack(fill="x", padx=16, pady=(2, 4))
        self._nav(side, "home", "⌂  Home")
        self._nav(side, "connect", "🔗  Connect")
        self._nav(side, "chat", "💬  Chat test")
        tk.Label(side, text="SETUP", bg=SIDE, fg="#8fd9a8", font=("Segoe UI", 9, "bold"), anchor="w").pack(fill="x", padx=16, pady=(12, 4))
        self._nav(side, "engine", "⬇  llama.cpp engine")
        self._nav(side, "models", "📦  Models")
        tk.Label(side, text="HELP", bg=SIDE, fg="#8fd9a8", font=("Segoe UI", 9, "bold"), anchor="w").pack(fill="x", padx=16, pady=(12, 4))
        self._nav(side, "logs", "≣  Logs")
        tk.Button(side, text="⚙  Settings…", bg=SIDE, fg=SIDETX, relief="flat", anchor="w",
                  padx=12, pady=8, font=("Segoe UI", 11), command=self._open_settings).pack(fill="x", padx=8)
        foot = tk.Frame(side, bg=SIDE)
        foot.pack(side="bottom", fill="x", padx=10, pady=10)
        row = tk.Frame(foot, bg=SIDE)
        row.pack(fill="x")
        self.dot_label = tk.Label(row, text="●", bg=SIDE, fg="#4d8a63", font=("Segoe UI", 12))
        self.dot_label.pack(side="left")
        self.status_label = tk.Label(row, text="STOPPED", bg=SIDE, fg=SIDETX, font=("Segoe UI", 10, "bold"))
        self.status_label.pack(side="left", padx=(6, 0))
        self.uptime_label = tk.Label(row, text="", bg=SIDE, fg="#8fd9a8", font=("Segoe UI", 9))
        self.uptime_label.pack(side="left", padx=(6, 0))
        self.status_detail = tk.Label(foot, text="", bg=SIDE, fg="#8fd9a8", font=("Segoe UI", 9), wraplength=180, justify="left", anchor="w")
        self.status_detail.pack(fill="x", pady=(4, 8))
        btns = tk.Frame(foot, bg=SIDE)
        btns.pack(fill="x")
        self.btn_start_side = self._strong_btn(btns, "▶ Start", "go", self._on_start, pady=9)
        self.btn_start_side.pack(side="left", fill="x", expand=True, padx=(0, 4), pady=4)
        self.btn_stop_side = self._strong_btn(btns, "■ Stop", "stop", self._on_stop, pady=9)
        self.btn_stop_side.configure(state="disabled")
        self.btn_stop_side.pack(side="left", fill="x", expand=True, padx=(4, 0), pady=4)

        main = tk.Frame(self, bg=BG)
        main.pack(side="left", fill="both", expand=True)
        top = tk.Frame(main, bg=BG)
        top.pack(fill="x", padx=16, pady=(12, 4))
        self.view_title = tk.Label(top, text="Home", bg=BG, fg=SIDETX, font=("Segoe UI", 20, "bold"), anchor="w")
        self.view_title.pack(side="left")
        self.conn_pill = tk.Label(top, text="server stopped", bg=SELD, fg=CYAN, font=("Segoe UI", 10, "bold"), padx=10, pady=3)
        self.conn_pill.pack(side="right")
        self.view_sub = tk.Label(main, text="", bg=BG, fg="#8fd9a8", font=("Segoe UI", 11), anchor="w")
        self.view_sub.pack(fill="x", padx=16, pady=(0, 6))

        self.pages = {}
        for name in ("home", "connect", "chat", "engine", "models", "logs"):
            page = tk.Frame(main, bg=BG)
            page.pack(fill="both", expand=True, padx=16, pady=(0, 8))
            self.pages[name] = page
        self._build_home(self.pages["home"])
        self._build_engine(self.pages["engine"])
        self._build_models(self.pages["models"])
        self._build_connect(self.pages["connect"])
        self._build_chat(self.pages["chat"])
        self._build_logs(self.pages["logs"])
        self._show("home")

    def _nav(self, side, name, text):
        b = tk.Button(side, text=text, bg=SIDE, fg=DIM, relief="flat", anchor="w",
                      padx=14, pady=10, font=("Segoe UI", 12), command=lambda n=name: self._show(n))
        b.pack(fill="x", padx=8, pady=1)
        self.nav_buttons[name] = b

    def _show(self, name):
        titles = {
            "home": ("Home", "Start the server. Then copy the 4 values into your tool."),
            "connect": ("Connect", "4 values for any IDE or tool. Copy and paste."),
            "chat": ("Chat test", "One message to the running server."),
            "engine": ("Setup — llama.cpp engine", "The engine runs your models. Set its folder here."),
            "models": ("Setup — Models", "Your .gguf model files. Pick the folder here."),
            "logs": ("Logs", "Server output, live."),
        }
        for n, page in self.pages.items():
            if n == name:
                page.pack(fill="both", expand=True, padx=16, pady=(0, 8))
            else:
                page.pack_forget()
        for n, b in self.nav_buttons.items():
            b.configure(bg=SELD if n == name else SIDE, fg=NEON if n == name else DIM)
        t, s = titles[name]
        self.view_title.configure(text=t)
        self.view_sub.configure(text=s)

    def _card(self, parent, title, hint=""):
        # Matrix panel: dark sheet, neon top rule, soft outer shadow.
        shadow = tk.Frame(parent, bg="#000000")
        shadow.pack(fill="x", pady=(0, 2), padx=(4, 0))
        card = tk.Frame(parent, bg=PANEL2, highlightbackground=LINE, highlightthickness=1)
        card.pack(fill="x", pady=(0, 10), padx=(0, 4))
        rule = tk.Frame(card, bg=LINE, height=2)
        rule.pack(fill="x")
        inner = tk.Frame(card, bg=PANEL)
        inner.pack(fill="both", expand=True, padx=16, pady=(8, 12))
        tk.Label(inner, text=title, bg=PANEL, fg=NEON2, font=("Segoe UI", 13, "bold"), anchor="w").pack(fill="x")
        if hint:
            tk.Label(inner, text=hint, bg=PANEL, fg=DIM, font=("Segoe UI", 10), wraplength=680, justify="left", anchor="w").pack(fill="x", pady=(2, 8))
        return inner

    def _strong_btn(self, parent, text, kind, command, **kw):
        if kind == "go":
            bg, fg, abg, afg = GO, INK, GODEEP, NEON2
        elif kind == "stop":
            bg, fg, abg, afg = STOPC, "white", "#8f2a22", NEON2
        else:
            bg, fg, abg, afg = BTN, NEON2, "#232f29", NEON2
        return tk.Button(parent, text=text, bg=bg, fg=fg, activebackground=abg,
                         activeforeground=afg, relief="solid", bd=2,
                         highlightbackground=bg, highlightthickness=0,
                         font=kw.pop("font", ("Segoe UI", 11, "bold")),
                         padx=kw.pop("padx", 16), pady=kw.pop("pady", 8),
                         command=command, **kw)

    def _set_btn_kind(self, btn, kind):
        if kind == "go":
            btn.configure(bg=GO, fg=INK, activebackground=GODEEP, activeforeground=NEON2)
        elif kind == "stop":
            btn.configure(bg=STOPC, fg="white", activebackground="#8f2a22", activeforeground=NEON2)
        else:
            btn.configure(bg=BTN, fg=NEON2, activebackground="#232f29", activeforeground=NEON2)

    def _build_home(self, page):
        eng = self._card(page, "⬇ llama.cpp engine", "Shown only when the engine is missing. Open Setup to download it, or read the guide.")
        self.engine_frame = eng.master
        self.engine_text = tk.Label(eng, text="", bg=PANEL, fg=DIM, font=("Segoe UI", 10), wraplength=680, justify="left", anchor="w")
        self.engine_text.pack(fill="x", pady=(2, 6))
        tk.Button(eng, text="Open Setup — llama.cpp engine →", bg=BTN, fg=NEON2, relief="flat",
                  font=("Segoe UI", 10, "bold"), padx=14, pady=7,
                  command=lambda: self._show("engine")).pack(anchor="w")

        srv = self._card(page, "Server", "One button starts llama-server with your model. One button stops it.")
        self.home_state = tk.Label(srv, text="Stopped", bg=PANEL, fg=NEON2, font=("Segoe UI", 28, "bold"), anchor="w")
        self.home_state.pack(fill="x", pady=(4, 8))
        row = tk.Frame(srv, bg=PANEL)
        row.pack(fill="x")
        self.btn_start = self._strong_btn(row, "▶ Start server", "go", self._on_start,
                                          font=("Segoe UI", 12, "bold"), padx=22, pady=11)
        self.btn_start.pack(side="left")
        self.btn_stop = self._strong_btn(row, "■ Stop", "stop", self._on_stop,
                                         font=("Segoe UI", 12, "bold"), padx=22, pady=11)
        self.btn_stop.configure(state="disabled")
        self.btn_stop.pack(side="left", padx=(10, 0))
        tk.Button(row, text="Test API", bg=BTN, fg=NEON2, relief="flat", padx=16, pady=10,
                  command=self._on_test).pack(side="left", padx=(10, 0))
        self.home_detail = tk.Label(srv, text="", bg=PANEL, fg=DIM, font=("Segoe UI", 9), anchor="w")
        self.home_detail.pack(fill="x", pady=(8, 0))

        mod = self._card(page, "Model", "Pick the .gguf file. It starts when you press Start.")
        tk.Label(mod, text="Model file", bg=PANEL, fg=DIM, font=("Segoe UI", 9), anchor="w").pack(fill="x")
        row2 = tk.Frame(mod, bg=PANEL)
        row2.pack(fill="x", pady=(2, 4))
        self.model_var = tk.StringVar()
        self.model_box = ttk.Combobox(row2, textvariable=self.model_var, state="readonly", width=62)
        self.model_box.configure(style="TCombobox")
        self.model_box.pack(side="left", fill="x", expand=True, ipady=3)
        self.model_box.bind("<<ComboboxSelected>>", self._on_model_changed)
        tk.Button(row2, text="↻ Rescan", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=5,
                  command=self.refresh_models).pack(side="left", padx=(8, 0))
        self.model_meta = tk.Label(mod, text="", bg=PANEL, fg=DIM, font=("Segoe UI", 9), anchor="w", wraplength=680, justify="left")
        self.model_meta.pack(fill="x", pady=(2, 0))
        self.warn_label = tk.Label(mod, text="", bg=PANEL, fg=WARN, font=("Segoe UI", 9), wraplength=680, justify="left", anchor="w")
        self.warn_label.pack(fill="x")

        conn = self._card(page, "🔗 Connect any IDE or tool", "Copy these 4 values into VS Code, Antigravity, Claude Code, Zed, Freebuff, or any tool.")
        row3 = tk.Frame(conn, bg=PANEL)
        row3.pack(fill="x")
        tk.Button(row3, text="📋 Copy all 4", bg=BTN, fg=NEON2, relief="flat", font=("Segoe UI", 11, "bold"),
                  padx=16, pady=8, command=self._copy_all).pack(side="left")
        self.btn_reveal_home = tk.Button(row3, text="Show key", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=8,
                                         command=self._toggle_reveal)
        self.btn_reveal_home.pack(side="left", padx=(8, 0))
        tk.Button(row3, text="Open Connect page →", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=8,
                  command=lambda: self._show("connect")).pack(side="left", padx=(8, 0))
        self.home_conn = tk.Label(conn, text="", bg=PANEL, fg=DIM, font=("Segoe UI", 9), anchor="w")
        self.home_conn.pack(fill="x", pady=(8, 0))

    def _build_engine(self, page):
        card = self._card(page, "⬇ llama.cpp engine", "This is the program that runs your models. It must sit in the engine folder below.")
        tk.Label(card, text="Engine folder", bg=PANEL, fg=DIM, font=("Segoe UI", 10), anchor="w").pack(fill="x")
        row = tk.Frame(card, bg=PANEL)
        row.pack(fill="x", pady=(4, 8))
        self.engine_path_var = tk.StringVar()
        e = tk.Entry(row, textvariable=self.engine_path_var, bg=INSET, fg=NEON2,
                     insertbackground=NEON, relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1, font=("Consolas", 11))
        e.pack(side="left", fill="x", expand=True)
        tk.Button(row, text="Browse…", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=6,
                  command=self._browse_engine).pack(side="left", padx=(8, 0))
        tk.Button(row, text="Open folder ↗", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=6,
                  command=self._open_engine_folder).pack(side="left", padx=(8, 0))
        self.engine_status_label = tk.Label(card, text="", bg=PANEL, fg=NEON2, font=("Segoe UI", 13, "bold"), anchor="w")
        self.engine_status_label.pack(fill="x", pady=(6, 2))
        self.engine_detail_label = tk.Label(card, text="", bg=PANEL, fg=DIM, font=("Segoe UI", 10), wraplength=680, justify="left", anchor="w")
        self.engine_detail_label.pack(fill="x")
        dl = self._card(page, "⬇ Download llama.cpp engine", "One click: find the latest Windows build, download it, unzip it above. Asks first.")
        self.engine_progress = ttk.Progressbar(dl, mode="determinate", maximum=100)
        self.engine_progress.pack(fill="x", pady=(6, 4))
        self.engine_dl_label = tk.Label(dl, text="Not started yet.", bg=PANEL, fg=DIM, font=("Segoe UI", 10), anchor="w")
        self.engine_dl_label.pack(fill="x", pady=(0, 8))
        rowd = tk.Frame(dl, bg=PANEL)
        rowd.pack(fill="x")
        self.btn_download_engine = self._strong_btn(
            rowd, "⬇ Download llama.cpp engine", "go", self._on_download_engine,
            font=("Segoe UI", 12, "bold"), padx=20, pady=11)
        self.btn_download_engine.pack(side="left")
        self._strong_btn(rowd, "Manual guide (no download)", "std", self._open_manual_guide,
                         padx=16, pady=10).pack(side="left", padx=(10, 0))
        tk.Label(dl, text="Size is a few hundred MB. Resume works if the internet drops.", bg=PANEL, fg=DIM, font=("Segoe UI", 9)).pack(anchor="w", pady=(8, 0))

    def _open_manual_guide(self):
        win = tk.Toplevel(self)
        win.title("Manual guide — install llama.cpp yourself")
        win.configure(bg=PANEL)
        win.geometry("640x520")
        body = tk.Frame(win, bg=PANEL)
        body.pack(fill="both", expand=True, padx=16, pady=12)
        tk.Label(body, text="Install llama.cpp by hand (5 steps)", bg=PANEL, fg=NEON2,
                 font=("Segoe UI", 15, "bold"), anchor="w").pack(fill="x", pady=(0, 8))
        steps = (
            "1. Open this page in your browser:\n"
            "   https://github.com/ggml-org/llama.cpp/releases\n\n"
            "2. Open the newest release at the top.\n\n"
            "3. Download the file that ends with  -bin-win-cpu-x64.zip\n"
            "   (on an ARM PC: -bin-win-cpu-arm64.zip).\n\n"
            "4. Unzip it. Put every file inside the engine folder:\n"
            f"   {self.core.engine_dir}\n\n"
            "5. Come back here. Press Browse… if the folder differs, then Rescan Models and Start.\n\n"
            "Tip: this app never downloads models. Models stay yours to choose."
        )
        txt = tk.Text(body, height=16, bg=BTN, fg=NEON2, relief="flat", font=("Segoe UI", 11), wrap="word")
        txt.pack(fill="both", expand=True)
        txt.insert("1.0", steps)
        txt.configure(state="disabled")
        row = tk.Frame(body, bg=PANEL)
        row.pack(fill="x", pady=(10, 0))
        tk.Button(row, text="Open releases page ↗", bg=GO, fg=INK, relief="solid", bd=2,
                  highlightbackground=GO, font=("Segoe UI", 11, "bold"), padx=14, pady=8,
                  command=lambda: __import__("webbrowser").open("https://github.com/ggml-org/llama.cpp/releases")).pack(side="left")
        tk.Button(row, text="Open engine folder ↗", bg=BTN, fg=NEON2, relief="flat", padx=14, pady=8,
                  command=self._open_engine_folder).pack(side="left", padx=(8, 0))
        tk.Button(row, text="Close", bg=BTN, fg=NEON2, relief="flat", padx=14, pady=8,
                  command=win.destroy).pack(side="right")
        win.transient(self)
        win.lift()

    def _on_download_engine(self):
        if self.core.engine_installed():
            messagebox.showinfo("ModelDock", "Engine is already installed.\n" + str(self.core.exe_path()))
            return
        if messagebox.askyesno("ModelDock", "Download the latest llama.cpp engine?\n\n"
                               "It downloads the Windows build from GitHub, shows progress, "
                               "and unzips it into your engine folder.\n"
                               "Size: a few hundred MB. Continue?"):
            self.btn_download_engine.configure(state="disabled", text="Downloading…")
            threading.Thread(target=self._engine_worker, daemon=True).start()

    def _engine_worker(self):
        def progress(done, total, pct):
            def ui():
                self.engine_progress["value"] = pct
                mb = total // 1048576 if total else 0
                self.engine_dl_label.configure(
                    text=f"Downloading… {pct}%  ({done // 1048576}/{mb} MB)")
            self.after(0, ui)
        try:
            progress(0, 0, 0)
            self.after(0, lambda: self.engine_dl_label.configure(text="Finding the latest build…"))
            tag, url, name, size = latest_engine_asset()
            engine_dir = self.core.engine_dir
            engine_dir.mkdir(parents=True, exist_ok=True)
            dl_dir = APP_DIR / "downloads"
            dl_dir.mkdir(parents=True, exist_ok=True)
            zip_path = dl_dir / name
            self.after(0, lambda: self.engine_dl_label.configure(
                text=f"Downloading {name} ({size // 1048576} MB)…"))
            download_file(url, str(zip_path), size, progress)
            self.after(0, lambda: self.engine_dl_label.configure(text="Download done. Unzipping…"))
            extract_dir = dl_dir / "extract"
            if extract_dir.exists():
                shutil.rmtree(extract_dir, ignore_errors=True)
            extract_dir.mkdir(parents=True, exist_ok=True)
            root = extract_dir.resolve()
            with zipfile.ZipFile(zip_path) as zf:
                for member in zf.namelist():
                    target = (extract_dir / member).resolve()
                    if root not in target.parents and target != root:
                        continue
                    zf.extract(member, extract_dir)
            found = next(extract_dir.rglob("llama-server.exe"), None)
            if not found:
                raise RuntimeError("llama-server.exe not found inside the downloaded zip.")
            for f in found.parent.iterdir():
                if f.is_file():
                    shutil.copy2(f, engine_dir / f.name)
            if not (engine_dir / "llama-server.exe").is_file():
                raise RuntimeError("Install failed: llama-server.exe missing after unzip.")
            self.core.settings["engine"] = str(engine_dir)
            self.core.save_settings()
            shutil.rmtree(extract_dir, ignore_errors=True)
            try:
                zip_path.unlink()
            except Exception:
                pass
            self.core.log(f"[app] engine installed: {tag} -> {engine_dir}")

            def done():
                self.engine_progress["value"] = 100
                self.engine_dl_label.configure(text=f"llama.cpp {tag} installed ✓ Pick a model, then Start.")
                self.btn_download_engine.configure(state="normal", text="⬇ Download llama.cpp engine")
                self.refresh_all()
                self._toast("Engine installed ✓")
            self.after(0, done)
        except Exception as exc:
            def fail():
                self.engine_dl_label.configure(text=f"Failed: {exc}")
                self.btn_download_engine.configure(state="normal", text="⬇ Download llama.cpp engine")
                messagebox.showerror("ModelDock", f"Engine download failed:\n{exc}\n\nTip: open the Manual guide and install by hand.")
            self.after(0, fail)


    def _build_models(self, page):
        card = self._card(page, "📦 Models folder", "Your .gguf files live here. The app reads this folder and shows every model in it.")
        tk.Label(card, text="Models folder", bg=PANEL, fg=DIM, font=("Segoe UI", 10), anchor="w").pack(fill="x")
        row = tk.Frame(card, bg=PANEL)
        row.pack(fill="x", pady=(4, 8))
        self.models_path_var = tk.StringVar()
        e = tk.Entry(row, textvariable=self.models_path_var, bg=INSET, fg=NEON2,
                     insertbackground=NEON, relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1, font=("Consolas", 11))
        e.pack(side="left", fill="x", expand=True)
        tk.Button(row, text="Browse…", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=6,
                  command=self._browse_models).pack(side="left", padx=(8, 0))
        tk.Button(row, text="Open folder ↗", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=6,
                  command=self._open_models_folder).pack(side="left", padx=(8, 0))
        tk.Button(row, text="↻ Rescan", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=6,
                  command=self.refresh_models).pack(side="left", padx=(8, 0))
        self.models_count_label = tk.Label(card, text="", bg=PANEL, fg=DIM, font=("Segoe UI", 10), anchor="w", wraplength=680, justify="left")
        self.models_count_label.pack(fill="x", pady=(2, 6))
        lst = self._card(page, "Models in this folder")
        cols = tk.Frame(lst, bg=PANEL)
        cols.pack(fill="x")
        tk.Label(cols, text="Model file", bg=PANEL, fg=DIM, font=("Segoe UI", 9, "bold"), anchor="w").pack(side="left", fill="x", expand=True)
        tk.Label(cols, text="Size", bg=PANEL, fg=DIM, font=("Segoe UI", 9, "bold"), anchor="e").pack(side="right")
        self.models_list_box = tk.Listbox(lst, height=9, bg=INSET, fg=NEON2, relief="flat",
                                          font=("Consolas", 10), selectbackground=SELD, activestyle="none")
        self.models_list_box.pack(fill="x", pady=(6, 2))
        self.models_list_box.bind("<<ListboxSelect>>", self._on_model_list_select)
        dl = self._card(page, "Get a model (later)", "A starter-model list with one-click download comes in a later step, only with your OK.")
        tk.Button(dl, text="Model download comes later", bg=BTN, fg=DIM,
                  relief="flat", padx=16, pady=9, state="disabled").pack(anchor="w", pady=(4, 2))

    def _browse_engine(self):
        chosen = filedialog.askdirectory(parent=self, title="Choose llama.cpp folder",
                                         initialdir=str(self.core.engine_dir))
        if chosen:
            self.core.settings["engine"] = chosen
            self.core.save_settings()
            self.refresh_all()

    def _browse_models(self):
        chosen = filedialog.askdirectory(parent=self, title="Choose models folder",
                                         initialdir=str(self.core.models_dir))
        if chosen:
            self.core.settings["models_folder"] = chosen
            self.core.save_settings()
            self.refresh_all()

    def _open_engine_folder(self):
        folder = self.core.engine_dir
        folder.mkdir(parents=True, exist_ok=True)
        os.startfile(str(folder))

    def _open_models_folder(self):
        folder = self.core.models_dir
        folder.mkdir(parents=True, exist_ok=True)
        os.startfile(str(folder))

    def _on_model_list_select(self, _event=None):
        sel = self.models_list_box.curselection()
        if not sel:
            return
        name = self._model_names[int(sel[0])]
        self.core.settings["model"] = name
        self.core.save_settings()
        self.model_var.set(name)
        self._toast("Selected: " + name)


    def _build_connect(self, page):
        card = self._card(page, "🔗 Copy these 4 values — paste into your tool",
                          "Works with VS Code, Antigravity, Claude Code, Zed, Freebuff, agents, and scripts. No config file is written. You paste, your tool connects.")
        self.conn_vars = {}
        for key, label in (("url", "API URL (Base URL)"), ("key", "API Key"), ("model", "Model ID"), ("ctx", "Context window")):
            tk.Label(card, text=label, bg=PANEL, fg=DIM, font=("Segoe UI", 9), anchor="w").pack(fill="x", pady=(6, 2))
            row = tk.Frame(card, bg=PANEL)
            row.pack(fill="x")
            var = tk.StringVar()
            self.conn_vars[key] = var
            # Read-only Entry turns white on Windows. A Label box stays dark always.
            # Copy buttons read from conn_vars, so nothing changes for the user.
            e = tk.Label(row, textvariable=var, bg=INSET, fg=NEON2, anchor="w",
                         relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1,
                         font=("Consolas", 11), padx=8, pady=5)
            e.pack(side="left", fill="x", expand=True)
            tk.Button(row, text="Copy", bg=BTN, fg=NEON2, relief="flat", padx=12,
                      command=lambda k=key: self._copy_value(k)).pack(side="left", padx=(8, 0))
        row = tk.Frame(card, bg=PANEL)
        row.pack(fill="x", pady=(14, 0))
        tk.Button(row, text="📋 Copy all 4", bg=BTN, fg=NEON2, relief="flat", font=("Segoe UI", 11, "bold"),
                  padx=16, pady=8, command=self._copy_all).pack(side="left")
        tk.Button(row, text="Copy .env", bg=BTN, fg=NEON2, relief="flat", padx=14, pady=8,
                  command=self._copy_env).pack(side="left", padx=(8, 0))
        tk.Button(row, text="Test API", bg=BTN, fg=NEON2, relief="flat", padx=14, pady=8,
                  command=self._on_test).pack(side="left", padx=(8, 0))
        tk.Button(row, text="llama Web UI ↗", bg=BTN, fg=NEON2, relief="flat", padx=14, pady=8,
                  command=self._open_webui).pack(side="left", padx=(8, 0))

        block = self._card(page, "Paste block (for notes or chat)", "Same 4 values as text. Copy it anywhere.")
        self.snippet = tk.Text(block, height=6, bg=INSET, fg=NEON2, relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1,
                               font=("Consolas", 10), wrap="word")
        self.snippet.pack(fill="x")
        self.snippet.configure(state="disabled")

    def _build_chat(self, page):
        card = self._card(page, "💬 Chat test", "Sends one message to the running server. Start the server on Home first.")
        row = tk.Frame(card, bg=PANEL)
        row.pack(fill="x")
        self.chat_var = tk.StringVar()
        e = tk.Entry(row, textvariable=self.chat_var, bg=INSET, fg=NEON2, insertbackground=NEON,
                     relief="flat", font=("Segoe UI", 11))
        e.pack(side="left", fill="x", expand=True)
        e.bind("<Return>", lambda _e: self._on_chat())
        self.btn_chat = self._strong_btn(row, "Send", "go", self._on_chat,
                                         font=("Segoe UI", 12, "bold"), padx=20, pady=9)
        self.btn_chat.pack(side="left", padx=(8, 0))
        rep = self._card(page, "Reply")
        self.chat_out = tk.Text(rep, height=12, bg=INSET, fg=NEON2, relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1,
                                font=("Segoe UI", 11), wrap="word")
        self.chat_out.pack(fill="both", expand=True)
        self.chat_out.insert("1.0", "Reply will show here.")

    def _build_logs(self, page):
        card = self._card(page, "≣ Live logs", "Server output as it happens. If Start fails, read the last red lines here.")
        row = tk.Frame(card, bg=PANEL)
        row.pack(fill="x", pady=(0, 8))
        self.auto_scroll = tk.BooleanVar(value=True)
        tk.Checkbutton(row, text="Auto-scroll", variable=self.auto_scroll, bg=PANEL, fg=DIM,
                       selectcolor=CARD, activebackground=CARD).pack(side="left")
        tk.Button(row, text="Clear view", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=5,
                  command=self._clear_logs).pack(side="left", padx=(12, 0))
        tk.Button(row, text="Copy logs", bg=BTN, fg=NEON2, relief="flat", padx=12, pady=5,
                  command=self._copy_logs).pack(side="left", padx=(8, 0))
        self.log_box = tk.Text(card, height=18, bg=INSET, fg=NEON2, relief="solid", bd=1, highlightbackground=LINE, highlightthickness=1,
                               font=("Consolas", 9), wrap="word")
        self.log_box.pack(fill="both", expand=True)
        self.log_box.tag_configure("err", foreground=ERRT)
        self.log_box.tag_configure("warn", foreground=WARN)
        self.log_box.tag_configure("ok", foreground=NEON)
        self.log_box.insert("1.0", "Waiting for server output...  (start the server first)\n")

    # -- refresh ---------------------------------------------------
    def refresh_models(self):
        self.engine_path_var.set(str(self.core.engine_dir))
        self.models_path_var.set(str(self.core.models_dir))
        models = self.core.list_models()
        self._model_names = [m["name"] for m in models]
        self.models_list_box.delete(0, "end")
        for m in models:
            self.models_list_box.insert("end", m["name"])
        total = sum(m["size_bytes"] for m in models)
        if models:
            self.models_count_label.configure(
                text=f"{len(models)} model(s) · {fmt_size(total)} total · folder: {self.core.models_dir}")
        else:
            self.models_count_label.configure(
                text=f"No .gguf files here yet · folder: {self.core.models_dir}")
        names = [m["name"] for m in models]
        cur = self.core.settings.get("model") or ""
        if cur not in names and names:
            cur = names[0]
            self.core.settings["model"] = cur
            self.core.save_settings()
        self.model_box["values"] = names if names else ["No .gguf files found"]
        self.model_var.set(cur if names else "")
        chosen = next((m for m in models if m["name"] == cur), None)
        if chosen:
            self.model_meta.configure(text=f"{chosen['name']} · {fmt_size(chosen['size_bytes'])} · {len(models)} model(s)")
        elif names:
            self.model_meta.configure(text=f"{len(names)} model(s) found")
        else:
            self.model_meta.configure(text="No models yet. Open Settings (⚙ in the side menu) and set the GGUF models folder.")

    def refresh_connection(self):
        c = self.core.connection()
        self.conn_vars["url"].set(c["url"])
        key = c["key"]
        self.conn_vars["key"].set(key if self.reveal_key else ("•" * min(24, len(key)) if key else ""))
        self.conn_vars["model"].set(c["model"])
        self.conn_vars["ctx"].set(f"{c['ctx']:,} tokens")
        block = (f"API URL (Base URL): {c['url']}\nAPI Key: {key}\n"
                 f"Model ID: {c['model']}\nContext window: {c['ctx']:,} tokens")
        self.snippet.configure(state="normal")
        self.snippet.delete("1.0", "end")
        self.snippet.insert("1.0", block)
        self.snippet.configure(state="disabled")
        self.home_conn.configure(text=f"{c['url']}  ·  model {c['model']}  ·  {c['ctx']:,} tokens")

    def refresh_engine(self):
        installed = self.core.engine_installed()
        self.engine_status_label.configure(
            text="✓ Engine installed" if installed else "✗ Engine not found yet")
        self.engine_detail_label.configure(
            text=(f"Found: {self.core.exe_path()}" if installed else
                  f"Expected: {self.core.exe_path()}\nPut llama-server.exe in the folder above, or use Browse to point at your install."))
        if installed:
            self.engine_frame.pack_forget()
        else:
            if not self.engine_frame.winfo_manager():
                kids = self.pages["home"].winfo_children()
                before = kids[1] if len(kids) > 1 else None
                kwargs = {"fill": "x", "pady": (0, 10)}
                if before is not None:
                    kwargs["before"] = before
                self.engine_frame.pack(**kwargs)
            self.engine_text.configure(
                text=f"No engine yet. Expected: {self.core.exe_path()}\n"
                     "Open Setup — llama.cpp engine. Press Download engine there, or use the Manual guide.")

    def refresh_status(self):
        st = self.core.status
        self.status_label.configure(text=st)
        color = {"RUNNING": OKC, "STARTING": WARN, "ERROR": ERRC}.get(st, "#4d8a63")
        self.dot_label.configure(fg=color)
        self.status_detail.configure(text=self.core.status_text)
        up = self.core.uptime_text()
        self.uptime_label.configure(text=f"· up {up}" if up else "")
        self.home_state.configure(text=st.capitalize())
        loaded = ", ".join(self.core.loaded_models)
        self.home_detail.configure(text=self.core.status_text + (f" · models: {loaded}" if loaded else ""))
        running = st in ("RUNNING", "STARTING")
        for b in (self.btn_start, self.btn_start_side):
            b.configure(state="disabled" if running else "normal")
            self._set_btn_kind(b, "go")
        for b in (self.btn_stop, self.btn_stop_side):
            b.configure(state="normal" if running else "disabled")
            self._set_btn_kind(b, "stop")
        if st == "RUNNING":
            self.conn_pill.configure(text="● running — paste now", fg=NEON)
        elif st == "STARTING":
            self.conn_pill.configure(text="starting… wait", fg=WARN)
        else:
            self.conn_pill.configure(text="server stopped — start it first", fg=WARN)
        self.warn_label.configure(text="  ·  ".join(self.core.warnings()))

    def refresh_all(self):
        self.refresh_models()
        self.refresh_connection()
        self.refresh_engine()
        self.refresh_status()

    def _tick(self):
        # drain log queue
        try:
            while True:
                line = self.core.log_queue.get_nowait()
                tag = ""
                low = line.lower()
                if "error" in low or line.startswith(("E ", "E\t")):
                    tag = "err"
                elif "warning" in low or line.startswith(("W ", "W\t")):
                    tag = "warn"
                elif "listening" in low or "online" in low:
                    tag = "ok"
                self.log_box.insert("end", line + "\n", tag)
                if self.auto_scroll.get():
                    self.log_box.see("end")
        except queue.Empty:
            pass
        self.refresh_status()
        self.after(600, self._tick)

    # -- actions ---------------------------------------------------
    def _on_model_changed(self, _event=None):
        name = self.model_var.get()
        if name and name != "No .gguf files found":
            self.core.settings["model"] = name
            self.core.save_settings()

    def _on_start(self):
        if not self.core.engine_installed():
            messagebox.showwarning("ModelDock", "No engine yet.\nEngine download is a later step. This build downloads nothing.")
            return
        r = self.core.start()
        if r["ok"]:
            self._toast("Server starting…")
        else:
            messagebox.showerror("ModelDock", r.get("error", "Start failed"))
        self.refresh_status()

    def _on_stop(self):
        self.core.stop()
        self._toast("Server stopping…")
        self.refresh_status()

    def _on_test(self):
        self._toast("Testing /v1/models …")
        self.update_idletasks()

        def work():
            r = self.core.test_api()
            if r["ok"]:
                msg = "Connected ✓  " + ", ".join(r.get("models") or [])
                self.after(0, lambda: self._toast(msg))
            else:
                self.after(0, lambda: messagebox.showerror("ModelDock", "Test failed: " + r.get("error", "")))
        threading.Thread(target=work, daemon=True).start()

    def _on_chat(self):
        prompt = self.chat_var.get().strip()
        if not prompt:
            return
        self.chat_out.delete("1.0", "end")
        self.chat_out.insert("1.0", "Sending… (first reply can be slow)")
        self.btn_chat.configure(state="disabled")

        def work():
            r = self.core.chat(prompt)

            def done():
                self.btn_chat.configure(state="normal")
                self.chat_out.delete("1.0", "end")
                if r["ok"]:
                    txt = (r.get("reply") or "(empty reply)") + f"\n\n— {r.get('seconds')}s"
                else:
                    txt = "Error: " + (r.get("error") or "chat failed — is the server running?")
                self.chat_out.insert("1.0", txt)
            self.after(0, done)
        threading.Thread(target=work, daemon=True).start()

    def _open_settings(self):
        SettingsDialog(self, self.core, self.refresh_all)

    def _open_webui(self):
        import webbrowser
        port = safe_int(self.core.settings.get("port"), 8080, 1, 65535)
        webbrowser.open(f"http://127.0.0.1:{port}/")

    def _toggle_reveal(self):
        self.reveal_key = not self.reveal_key
        self.btn_reveal_home.configure(text="Hide key" if self.reveal_key else "Show key")
        self.refresh_connection()

    def _copy_text(self, text, label):
        self.clipboard_clear()
        self.clipboard_append(text)
        self.update_idletasks()
        self._toast(label + " ✓")

    def _copy_value(self, key):
        c = self.core.connection()
        vals = {"url": c["url"], "key": c["key"], "model": c["model"], "ctx": f"{c['ctx']:,} tokens"}
        self._copy_text(vals[key], "Copied")

    def _copy_all(self):
        c = self.core.connection()
        block = (f"API URL (Base URL): {c['url']}\nAPI Key: {c['key']}\n"
                 f"Model ID: {c['model']}\nContext window: {c['ctx']:,} tokens")
        self._copy_text(block, "All 4 values copied")

    def _copy_env(self):
        c = self.core.connection()
        env = f"OPENAI_BASE_URL={c['url']}\nOPENAI_API_KEY={c['key']}\nOPENAI_MODEL={c['model']}"
        self._copy_text(env, ".env block copied")

    def _copy_logs(self):
        self._copy_text(self.log_box.get("1.0", "end"), "Logs copied")

    def _clear_logs(self):
        self.log_box.delete("1.0", "end")

    def _toast(self, msg):
        win = tk.Toplevel(self)
        win.withdraw()
        win.configure(bg=PANEL2)
        tk.Label(win, text=msg, bg=BTN, fg=NEON2, font=("Segoe UI", 10, "bold"), padx=16, pady=8).pack()
        win.update_idletasks()
        w = win.winfo_width(); h = win.winfo_height()
        x = self.winfo_rootx() + (self.winfo_width() - w) // 2
        y = self.winfo_rooty() + self.winfo_height() - h - 24
        win.geometry(f"+{max(0, x)}+{max(0, y)}")
        win.deiconify()
        win.after(2600, win.destroy)

    def _close(self):
        try:
            if self.core.is_running():
                self.core.stop()
        finally:
            self.destroy()


def main():
    app = App()
    app.mainloop()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
