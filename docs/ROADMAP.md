<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Roadmap

## Current Source Version: 0.3.2

The current source includes the native desktop client, Docker Engine API
integration, container/image/volume/network workflows, Compose support, a local
daemon IPC service, OS credential storage, and the Oxen AI workspace.
The repository contains a `v0.3.2` tag. Confirm GitHub Releases before relying
on an installer or published binary. Live Docker Desktop restart recovery
remains unverified.

## Release Validation

- Verify Windows and Linux CI against the exact release commit.
- Exercise the full Docker integration suite against a reachable Docker Engine.
- Build and validate the Windows MSI, including upgrade and uninstall behavior.
- Validate Linux/macOS compilation and packaging on native runners before
  claiming those platforms as supported.
- Validate Docker Desktop restart recovery against a live Engine.
- Repeat performance measurements against the current release source.
- Prepare future version tags only from `main` after release gates pass.

The current Windows host reports Docker CLI client API `1.57`, matching
Bollard 0.22's default API version. The Docker daemon endpoint was unavailable
during this validation, so this is not a live Engine compatibility result.

## Product Boundary

OxenDock is a management client for an existing Docker Engine. `oxendockd`
provides a separate local IPC service; it is not an OCI runtime or Docker
Engine replacement. A WSL2/native Linux runtime, OCI execution engine, and
Docker-compatible API server remain future work.

## Later Milestones

- Improve AI conversation durability and provider/platform validation.
- Complete Linux and macOS package/install/upgrade workflows.
- Continue UI accessibility and workflow audits.
- Reassess stable `1.0.0` readiness after platform and runtime gates pass.
- Define and validate proposed Pro, Team, and Enterprise capabilities without
  restricting essential local Community workflows.

*Roadmap subject to change based on community feedback and validation results.*
