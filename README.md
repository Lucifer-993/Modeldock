<p align="center">
  <img src="rust/icon_512.png" alt="ModelDock logo" width="160">
</p>

<h1 align="center">ModelDock</h1>

<p align="center"><strong>A simple Windows control center for connecting local models to your IDE and coding agents.</strong></p>

<p align="center">
  ☕ <a href="https://sultansingh.in/support/">Buy me a Chai</a>
  &nbsp;·&nbsp;
  🐛 <a href="https://github.com/Lucifer-993/modeldock/issues/new/choose">Report a bug or suggest an improvement</a>
</p>

<p align="center">Built by <a href="https://bhashya.in/ad">Ashapura Digitals</a></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-green.svg" alt="License: MIT"></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/platform-Windows-blue.svg" alt="Platform: Windows"></a>
</p>

ModelDock helps you start and stop `llama-server`, choose a local GGUF model, test the API, and copy connection settings into an IDE or coding agent that supports the OpenAI-compatible API.

> **Independent project disclaimer:** ModelDock is not made by, affiliated with, endorsed by, or sponsored by Meta, ggml.ai, or the llama.cpp project. It does not replace, modify, or include llama.cpp. It starts the separate `llama-server` executable you install or explicitly download. “Llama”, “llama.cpp”, and related names belong to their respective owners.

## Download

Download the Windows x64 app from [GitHub Releases](https://github.com/Lucifer-993/modeldock/releases/latest). The release contains the ModelDock app only; install or download llama.cpp separately, and provide your own GGUF model.

## Desktop preview

![ModelDock desktop control center](assets/modeldock-desktop-preview.png)

*Preview supplied by the author from an earlier build; the interface in this capture still shows its former “LlamaApp” label.*

## Features

- Start and stop `llama-server.exe` from a desktop interface.
- Select a `.gguf` model from a folder you choose.
- Copy the local API base URL, key, model ID, and context size into compatible IDEs and agents.
- Test the local API and send a chat-test message.
- View server logs and adjust runtime settings.
- Optionally configure a remote OpenAI-compatible API. In this mode, prompts go to the provider at the URL you configure.
- Keep the engine, models, settings, and logs in folders you control. No model is bundled.

## Requirements

- Windows 10 or later (64-bit x64; ARM64 builds of llama.cpp may also work).
- Either download a Windows llama.cpp release yourself, or use the app's explicit engine-download action.
- A compatible `.gguf` model file. Model requirements and licensing vary by model; review the model publisher's terms.

## Get started

1. Download a Windows release of [llama.cpp](https://github.com/ggml-org/llama.cpp/releases), or use **Setup → llama.cpp engine** in ModelDock. The engine download requires your action.
2. Obtain a GGUF model from its publisher and place it in a folder you control.
3. Open ModelDock, choose the engine and models folders in **Setup**, select a model, and start the server.
4. Open **Connect**, copy the displayed values, and enter them in your IDE or agent's OpenAI-compatible provider settings.
5. Use **Chat test** or **Test API** to check the local connection.

In the default local mode, the server binds to `127.0.0.1` and is reachable from software on the same computer. ModelDock does not expose it to your network. Keep the local API key private.

### Connection values

The app's **Connect** page is the source of truth for your selected model and settings:

| Setting | Typical value |
| --- | --- |
| API base URL | `http://127.0.0.1:8080/v1` (the port can be changed) |
| API key | The local key shown by ModelDock |
| Model ID | `local-model` |
| Context | The configured context window |

Client labels vary: some ask for a base URL, some for an API endpoint, and some for a custom OpenAI-compatible provider. Use the values displayed by the running app.

## Build from source

The Rust app is the primary version. Install Rust with [rustup](https://rustup.rs), then run:

```powershell
cd rust
cargo build --release
```

The executable is written to `rust\target\release\llamaapp.exe` (the internal executable name is retained for compatibility). On first run, the app stores its settings beside the executable and uses `llama.cpp`, `models`, and `downloads` folders beside it by default. You can choose other folders in Setup.

### Optional Python version

The `python` folder contains a Tkinter fallback implementation. Run `python\Run.bat` with Python 3.11 or newer. To package it as an executable, run `python\build_exe.bat`; PyInstaller is installed by that script.

The `web-panel` folder contains a note only; its earlier built application and source are not included.

## Privacy and network behavior

- In local mode, prompts go to the local `llama-server` process at `127.0.0.1`.
- Remote mode sends requests, including prompts, to the remote API URL and provider you configure. Review that provider's privacy and retention terms.
- The app checks GitHub for llama.cpp release information and contacts GitHub only for that check or when you explicitly request an engine download.
- Engine downloads are optional and user-initiated. Model files are never downloaded by ModelDock.
- Settings may contain local and remote API keys. `settings.json`, API profiles, logs, downloaded engines, and model files are excluded from this repository; do not share your own copies publicly.

## Support and community

- [Report a bug](https://github.com/Lucifer-993/modeldock/issues/new?template=bug_report.yml)
- [Request a feature](https://github.com/Lucifer-993/modeldock/issues/new?template=feature_request.yml)
- [Support ModelDock / Buy Me a Chai](https://sultansingh.in/support/)
- Created by [Ashapura Digital](https://bhashya.in/ad)

Please check existing issues before opening a new one. Do not include API keys, model files, private logs, or other sensitive information in a report.

## License

ModelDock is licensed under the [MIT License](LICENSE). llama.cpp and each model are separate works with their own licenses and terms.
