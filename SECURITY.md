# Security policy

## Reporting a vulnerability

Please do not report exploitable security issues in a public issue. Use [GitHub's private vulnerability reporting](https://github.com/Lucifer-993/modeldock/security/advisories/new) when available, or contact the maintainer through [Ashapura Digital](https://bhashya.in/ad).

Include only the information needed to reproduce and assess the issue. Do not send API keys, model files, or unrelated personal data.

## Security notes

- The local server is configured to listen on `127.0.0.1`; do not change it to a network interface unless you understand and secure the exposure.
- Treat local and remote API keys as secrets. ModelDock stores settings and API profiles on disk beside the app.
- Remote mode sends prompts to the configured remote API. Review the provider's privacy and retention policies.
- Download llama.cpp and models only from sources you trust, and review their respective licenses.
