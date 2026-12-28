# Engineering Readiness Checklist

This checklist tracks the broader feature-completeness, security, reliability,
performance, and release-readiness work. CI results for an earlier commit do not
substitute for validating the current working tree.

## Verified

- [x] GitHub Actions run `52241011803` passed on its tested commit (`d7be695`):
      Windows and Linux builds, formatting, Cargo check, tests, strict Clippy,
      release compilation, and Windows MSI generation.
- [x] Windows `cargo test --workspace --all-targets`: 37 tests passed on the
      current working tree.
- [x] Windows `cargo fmt --all -- --check` and strict workspace Clippy passed.
- [x] Windows Credential Manager and Linux Secret Service credential lifecycle
      tests passed; the macOS Keychain implementation still needs runtime testing.
- [x] Gemini API keys are sent in the request header rather than the URL; a
      request-construction regression test covers this.
- [x] AI prompt/action queue failures are surfaced, unsent prompts remain in the
      input, and proposed actions are labeled as submitted rather than executed.
- [x] Latest Windows release binary built successfully: 8,521,728 bytes; startup
      to window measured 1.27 seconds in one launch.
- [x] Settled-idle sampling measured 0.56% CPU in six 5-second intervals after a
      30-second warm-up, with 87.0 MiB working set and 37.3 MiB private bytes at
      the end of that sample. A separate sample measured 18.71% CPU, so this is
      not yet a stable benchmark.

## In Progress / Not Yet Verified

- [ ] Repeat performance measurements until idle CPU and memory results are
      stable; no comparable prior-source baseline exists.
- [ ] Run the complete current workspace suite on Linux after the AI UI changes;
      the prior Linux run passed before those three new tests were added.
- [ ] Run macOS credential lifecycle tests against Keychain.
- [ ] Compare startup, idle CPU, working set, and private bytes against a
      reproducible prior-source baseline. Existing README figures are not comparable.
- [ ] Measure UI responsiveness and memory during a repeatable AI streaming workload.
- [ ] Verify Gemini's native streaming API behavior and report actual compatibility
      separately from the other provider parsers.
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

- This feature branch is based on `main` at `65a1c6c`; the linked Actions run
  tested `d7be695`, not the current changes.
- No release has been published.
- macOS runtime validation and elevated Windows MSI lifecycle validation are not
  available in this environment.
