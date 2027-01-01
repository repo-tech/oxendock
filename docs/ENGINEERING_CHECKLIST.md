<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# Engineering Readiness Checklist

This checklist tracks the broader feature-completeness, security, reliability,
performance, and release-readiness work. CI results for an earlier commit do not
substitute for validating the current working tree.

## Verified

- [x] GitHub Actions run `52248023849` passed on its tested commit (`65a1c6c`):
      Windows and Linux builds, formatting, Cargo check, tests, strict Clippy,
      release compilation, and Windows MSI generation.
- [x] Windows `cargo test --workspace --all-targets -- --nocapture`: 52 tests
      passed on the 0.3.0 candidate; the two Docker Engine integration tests
      explicitly skipped because no daemon endpoint was reachable.
- [x] Windows formatting and strict Clippy passed after the latest provider
      stream parsing changes.
- [x] Linux `cargo test --workspace --all-targets` (42 tests) and strict Clippy
      passed before the latest provider stream parsing changes.
- [x] Windows Credential Manager and Linux Secret Service credential lifecycle
      tests passed; the macOS Keychain implementation still needs runtime testing.
- [x] Gemini API keys are sent in the request header rather than the URL; a
      request-construction regression test covers this.
- [x] AI prompt/action queue failures are surfaced, unsent prompts remain in the
      input, and proposed actions are labeled as submitted rather than executed.
- [x] AI tasks are reaped after completion; cancellation reports success only if
      abort wins over normal completion, with race and cleanup regression tests.
- [x] AI provider switching is disabled during an active response, and failures
      to persist the selected provider are surfaced to the user.
- [x] AI stream decoding preserves multibyte UTF-8 across transport chunks and
      processes final lines without a newline, with focused regression tests.
- [x] Malformed provider events and in-band provider errors now fail the stream
      instead of being silently dropped; parser regression tests cover all four
      providers and Gemini safety blocking.
- [x] Streaming replies require provider completion markers (Ollama `done`,
      OpenAI `[DONE]`, Anthropic `message_stop`, Gemini `finishReason`); a local
      mock test confirms clean early EOF is reported as an error.
- [x] Provider mock-server tests cover success/incremental chunks, refused
      connections, truncated HTTP bodies, malformed payloads, in-band errors,
      HTTP errors, empty replies, missing completion markers, Gemini request
      construction, API-key redaction, and cancellation; 13 focused tests passed.
- [x] Google's REST reference documents `streamGenerateContent?alt=sse` as a
      streaming endpoint; the Gemini client uses this native stream, not a unary
      response fallback. [REST reference](https://ai.google.dev/api/generate-content/stream-generate-content)
- [x] Existing Windows CLI build reports version `0.2.0`. Docker CLI client
      reports API `1.57`, matching Bollard 0.22's `API_DEFAULT_VERSION` (`1.57`).
      This is a version comparison only; the Docker daemon is unavailable, so no
      live Engine compatibility is claimed.
- [x] `0.3.0` candidate passed Windows workspace check, strict all-target/all-feature
      Clippy, and release compilation. The CLI reports `oxendock 0.3.0`.
- [x] A Windows release binary built successfully at 8,526,336 bytes before the
      latest provider parser changes; the recorded startup/resource sample also
      predates those changes.
- [x] Settled-idle sampling measured 0.56% CPU in six 5-second intervals after a
      30-second warm-up, with 87.0 MiB working set and 37.3 MiB private bytes at
      the end of that sample. A separate sample measured 18.71% CPU, so this is
      not yet a stable benchmark.

## Performance Measurement Notes

- The Windows x86-64 release executable measured 8,526,336 bytes (8.13 MiB).
- The recorded 1.27-second startup is a single process launch measured until a
  nonzero main-window handle appeared. It predates the latest AI stream-parser
  changes.
- The recorded working set and private-memory values (87.0 MiB and 37.3 MiB)
  came from the end of a repeated 30-second idle sample, also before the latest
  parser changes.
- Idle CPU was 0.56% across six 5-second intervals after a 30-second warm-up;
  a separate sample measured 18.71%. These readings vary and are not yet a
  stable benchmark.
- No comparable prior-source baseline exists. Earlier 5.13 MB / 14-test figures
  were measured on a different source revision and are not comparable.
- UI responsiveness and memory during a repeatable AI streaming workload have
  not been measured. Repeat measurements against the current binary before
  making performance comparisons.

## In Progress / Not Yet Verified

- [ ] Repeat performance measurements against the latest binary until idle CPU and
      memory results are stable; no comparable prior-source baseline exists.
- [ ] Re-run Linux tests and strict Clippy after the latest parser changes; WSL
      startup timed out, and cross-target checking lacks `x86_64-linux-gnu-gcc`.
- [ ] Run macOS credential lifecycle tests against Keychain.
- [ ] Compare startup, idle CPU, working set, and private bytes against a
      reproducible prior-source baseline. Existing README figures are not comparable.
- [ ] Measure UI responsiveness and memory during a repeatable AI streaming workload.
- [ ] Run a live Gemini stream request with a configured API credential to verify
      end-to-end compatibility; documentation and parser tests alone do not prove
      live provider behavior.
- [ ] Run the complete workspace suite on Linux CI after the workflow fix.
- [ ] Decide whether/how to persist AI conversation history; messages are currently
      held in memory only and are lost when the app exits.
- [ ] Audit all 13 sidebar pages, container details, logs, exec, monitoring,
      connection management, settings, and AI controls for real workflows and errors.
- [ ] Review accessibility, keyboard interactions, loading/empty/error states,
      Command Palette, Command Center, and native dialogs.
- [ ] Complete Linux and macOS packaging, application metadata, icons, and
      install/upgrade/uninstall validation; Windows MSI install lifecycle also needs
      validation in a suitable elevated environment.
- [ ] Re-run feature-branch CI on the exact current commit after repairing the
      workflow's checkout behavior.
- [ ] Run Docker integration tests against an available Engine; local Docker CLI
      client reports `29.10.2`/API `1.57`, but `desktop-linux`, `default`, and
      `kiri` daemon endpoints are unavailable.
- [ ] Complete `0.3.0` release gates on `main`; no `v0.3.0` tag was created.
- [ ] Generate and validate the 0.3.0 MSI on a Windows runner; local WiX Toolset
      executables are not installed, so no local MSI or installer hash was made.

## Environment / Release Notes

- This feature branch is eleven commits ahead of `main` at `65a1c6c`; the earlier
  recorded CI run tested only that base commit. Runs `52296668099` and
  `52297257487` failed during checkout before build steps: the first could not
  fetch the event SHA, and the second exposed the repository's SHA-256 object
  format. The workflows now initialize SHA-256 Git before checkout and verify
  the triggering SHA; a rerun is still pending.
- Remote tag `v0.2.0` exists and points to `f94ea36`. The source candidate is
  being advanced to `0.3.0`; its tag/release is intentionally deferred until
  `main`, CI, Docker Engine, and installer lifecycle gates pass.
- macOS runtime validation and elevated Windows MSI lifecycle validation are not
  available in this environment.
