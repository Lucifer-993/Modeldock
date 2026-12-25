# Contributing

Thanks for helping improve ModelDock.

## Before opening an issue

- Search existing issues for duplicates.
- Use the bug-report or feature-request form.
- Include your ModelDock version and Windows version when relevant.
- Redact API keys, tokens, private paths, personal data, and model details you do not want public. Do not attach model files.

## Changes

1. For a substantial change, open an issue first to agree on scope.
2. Keep pull requests focused and explain the user-visible effect.
3. Build the Rust app on Windows with `cd rust` and `cargo build --release`.
4. Manually check the affected Windows workflow. This project currently has no automated GUI test suite.

Do not add llama.cpp binaries, model files, API credentials, personal settings, or private logs.

## Scope and dependencies

ModelDock is a desktop control center that launches the separately installed llama.cpp server and presents connection details. Changes should preserve that separation. Respect the license and redistribution terms of every external project, runtime, engine, and model.
