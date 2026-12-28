# Security Policy

## Supported Versions

| Version | Supported | Notes |
|---------|-----------|-------|
| 0.2.0 | :white_check_mark: | Latest published release |

Version 0.3.0 is a release candidate under validation and is not published yet.

## Reporting Vulnerabilities

Please report security vulnerabilities via GitHub Issues with the `security` label.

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