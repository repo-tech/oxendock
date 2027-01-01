<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# Security Policy

## Supported Versions

| Version | Supported | Notes |
|---------|-----------|-------|
| 0.3.2 | :white_check_mark: | Current repository version; verify release artifacts on GitHub Releases |

Older versions may not receive fixes. Live Docker Desktop recovery for the
current source has not yet been verified in this environment.

## Reporting Vulnerabilities

Please use GitHub's [private vulnerability reporting page](https://github.com/repo-tech/oxendock/security/advisories/new) when available. Do not post credentials, exploit details, or unredacted logs in a public issue. If private reporting is unavailable, contact the maintainer through an official repository channel before sharing technical details publicly.

### What to Include

- Type of vulnerability
- Steps to reproduce
- Expected vs. actual behavior
- OxenDock version (`cargo pkgid`)
- Operating system
- Relevant error messages or logs

### Security Practices

- No credentials or tokens are ever committed to Git
- Settings and provider/registry profile metadata are persisted as JSON without secrets
- Provider and registry credentials use Windows Credential Manager, Linux Secret
  Service, or macOS Keychain; unsupported platforms fail instead of using plaintext
- Docker API calls are isolated in the async Rust runtime
- Docker daemon credentials remain controlled by Docker Desktop or Docker Engine
- The UI does not display or persist Docker credentials
- No container, image, or network data is fabricated

### Secure Development

- Dependency versions are pinned and verified
- Credentials are not persisted to environment variables
- CI workflows use least-privilege permissions

### Disclosure

Security issues will be addressed in timely manner. Please do not disclose
vulnerabilities publicly until a fix is released.
