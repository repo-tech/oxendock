# Engineering Readiness Checklist

This checklist tracks the broader feature-completeness, security, reliability,
performance, and release-readiness work. CI results for an earlier commit do not
substitute for validating the current working tree.

## Verified

- [x] GitHub Actions run `52248023849` passed on its tested commit (`65a1c6c`):
      Windows and Linux builds, formatting, Cargo check, tests, strict Clippy,
      release compilation, and Windows MSI generation.
- [x] Windows and Linux `cargo test --workspace --all-targets`: 42 tests passed
      on the current working tree for both platforms.
- [x] Windows formatting and strict Clippy, plus strict Linux Clippy, passed.
- [x] Windows Credential Manager and Linux Secret Service credential lifecycle
      tests passed; the macOS Keychain implementation still needs runtime testing.
- [x] Gemini API keys are sent in the request header rather than the URL; a
      request-construction regression test covers this.
- [x] AI prompt/action queue failures are surfaced, unsent prompts remain in the
      input, and proposed actions are labeled as submitted rather than executed.
- [x] AI tasks are reaped after completion; cancellation reports success only if
      abort wins over normal completion, with race and cleanup regression tests.
- [x] AI stream decoding preserves multibyte UTF-8 across transport chunks and
      processes final lines without a newline, with focused regression tests.
- [x] Google's REST reference documents `streamGenerateContent?alt=sse` as a
      streaming endpoint; the Gemini client uses this native stream, not a unary
      response fallback. [REST reference](https://ai.google.dev/api/generate-content/stream-generate-content)
- [x] Latest Windows release binary built successfully: 8,526,336 bytes. The
      recorded startup/resource sample predates the latest provider parser change.
- [x] Current Linux workspace tests and strict Clippy passed under WSL.
- [x] Settled-idle sampling measured 0.56% CPU in six 5-second intervals after a
      30-second warm-up, with 87.0 MiB working set and 37.3 MiB private bytes at
      the end of that sample. A separate sample measured 18.71% CPU, so this is
      not yet a stable benchmark.

## In Progress / Not Yet Verified

- [ ] Repeat performance measurements against the latest binary until idle CPU and
      memory results are stable; no comparable prior-source baseline exists.
- [ ] Run macOS credential lifecycle tests against Keychain.
- [ ] Compare startup, idle CPU, working set, and private bytes against a
      reproducible prior-source baseline. Existing README figures are not comparable.
- [ ] Measure UI responsiveness and memory during a repeatable AI streaming workload.
- [ ] Run a live Gemini stream request with a configured API credential to verify
      end-to-end compatibility; documentation and parser tests alone do not prove
      live provider behavior.
- [ ] Audit stream cancellation, abort-handle lifecycle, disconnect/malformed-response
      handling, provider switching, and conversation persistence.
- [ ] Audit all 13 sidebar pages, container details, logs, exec, monitoring,
      connection management, settings, and AI controls for real workflows and errors.
- [ ] Review accessibility, keyboard interactions, loading/empty/error states,
      Command Palette, Command Center, and native dialogs.
- [ ] Complete Linux and macOS packaging, application metadata, icons, and
      install/upgrade/uninstall validation; Windows MSI install lifecycle also needs
      validation in a suitable elevated environment.
- [ ] Re-run CI on the current changes before treating them as release-ready.

## Environment / Release Notes

- This feature branch is based on `main` at `65a1c6c`; CI run `52248023849`
  tested that base, not the current changes. The workflow runs on `main` pushes
  and PRs targeting `main`, not on this feature-branch push.
- No release has been published.
- macOS runtime validation and elevated Windows MSI lifecycle validation are not
  available in this environment.
