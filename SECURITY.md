# Security Policy

## Supported Versions

| Version | Supported | Notes |
|---------|-----------|-------|
| 0.1.0 | :white_check_mark: | Alpha release, no Docker Engine integration |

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
- Settings are persisted as JSON without sensitive data
- No external network calls in Phase 1
- All input validation happens through egui disabled states

### Secure Development

- Dependency versions are pinned and verified
- No environment variables containing secrets are used
- CI workflows use least-privilege permissions
- No secret scanning needed for Phase 1 (no credentials in code)

### Disclosure

Security issues will be addressed in timely manner. Please do not disclose
vulnerabilities publicly until a fix is released.