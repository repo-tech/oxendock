<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Installation

## Windows MSI

The Phase 1 release workflow produces an unsigned x64 MSI until an approved code
signing certificate is configured.

The MSI includes:

- OxenDock desktop application
- OxenDock CLI
- OxenDock daemon
- OxenDock license
- OxenDock icon
- Start Menu shortcut
- Desktop shortcut

Windows SmartScreen may warn for unsigned installers and executables.

The MSI uses a stable upgrade code and per-machine application directory:

```text
%ProgramFiles%\OxenDock
```

Normal uninstall does not delete OxenDock application data under the local
application data directory.

## Docker Desktop

Docker Desktop or another reachable Docker Engine is required for Docker
container operations. The OxenDock daemon itself does not execute containers.

## Starting OxenDock

Use the Start Menu shortcut or run:

```powershell
& "$env:ProgramFiles\OxenDock\bin\oxendock-desktop.exe"
```

Start the daemon through the CLI:

```powershell
& "$env:ProgramFiles\OxenDock\bin\oxendock.exe" daemon start
& "$env:ProgramFiles\OxenDock\bin\oxendock.exe" daemon status
& "$env:ProgramFiles\OxenDock\bin\oxendock.exe" daemon stop
```
