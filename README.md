//! OxenDock - Native Rust Desktop Container Management
//! 
//! A lightweight, native Rust desktop container management platform intended
//! to become a free, open-source alternative to Docker Desktop and OrbStack.
//! 
//! ## Current Status (Alpha - Phase 1)
//! 
//! ✅ GUI foundation (eframe + egui)
//! ✅ Host system monitoring (sysinfo: disk, CPU, memory)
//! ✅ Navigation (6 pages: Dashboard, Containers, Local Images, Cloud Hub, Volumes, Settings)
//! ✅ Engine status display (honest "Not configured" state)
//! ✅ Application settings with JSON persistence
//! ✅ Conventional commit messages
//! ✅ Semantic versioning (0.1.0)
//! ✅ Changelog maintenance
//! ✅ Release workflow automation
//! ✅ Git history discipline
//! ⏳ Planned: Docker Engine integration (Phase 2+)
 //! ❌ Not implemented: Fake data, simulated metrics
//! 
//! ## Product Vision
//! 
//! OxenDock aims to become a free, open-source alternative to Docker Desktop and OrbStack,
//! providing a native desktop container management experience with minimal footprint and maximal performance.
//! 
//! ## Technology Stack
//! 
//! - **Rust**: 1.100.1, target: x86_64-pc-windows-gnu
//! - **GUI**: eframe 0.29 + egui 0.29 (native desktop)
//! - **System**: sysinfo 0.33.1 (host metrics)
//! - **Runtime**: Tokio 1.full (background tasks)
//! - **Serialization**: serde + serde_json
//! - **Error handling**: anyhow + thiserror
//! - **Logging**: tracing + tracing-subscriber
//! 
//! ## Screenshots
//! 
//! <img src="https://raw.githubusercontent.com/repo-tech/oxendock/main/artwork/oxen-dock-dashboard.png" 
//!      alt="OxenDock Dashboard" 
//!      width="400"/>
//! <img src="https://raw.githubusercontent.com/repo-tech/oxendock/main/artwork/oxen-dock-sidebar.png" 
//!      alt="OxenDock Sidebar" 
//!      width="200"/>
//!
//! ## Installation
//!
//! ### From Source (Windows)
//!
//! ```powershell
//! // Prerequisites
//! 1. Install Rust: winget install -e ID=Foundation.Rustup
//! 2. Install Git: winget install Git.Git
//!
//! // Build and run
//! git clone https://github.com/repo-tech/oxendock.git
//! cd oxendock
//! cargo run --release
//! ```
//!
//! ### Binary Releases
//!
//! Pre-built Windows installers will be available on the GitHub Releases page once Phase 1 alpha is published.
//!
//! ## Build Instructions
//!
//! ```powershell
//! // Build debug
//! cargo run
//!
//! // Build release
//! cargo build --release
//!
//! // Check formatting
//! cargo fmt --all -- --check
//!
//! // Check compilation
//! cargo check
//!
//! // Run tests
//! cargo test
//!
//! // Run clippy
//! cargo clippy -- -D warnings
//! ```
//!
//! ## Development Setup
//!
//! ```powershell
//! // 1. Fork the repository on GitHub
//! // 2. Create a feature branch: git checkout -b feature/foo
//! // 3. Make changes following Conventional Commits
//! // 4. Run `cargo fmt --all -- --check` before committing
//! // 5. Run `cargo test` to verify no regressions
//! // 6. Commit with descriptive message: git commit -m 'feat(ui): add network monitoring'
//! // 7. Push: git push origin feature/foo
//! // 8. Open a Pull Request
//! ```
//!
//! ## Testing Instructions
//!
//! ```powershell
//! // Run all checks
//! cargo fmt --all -- --check
//! cargo check
//! cargo test
//! cargo clippy -- -D warnings
//! ```
//!
//! ## Roadmap
//!
//! ### Phase 1 (Complete) - Foundation
//! - GUI foundation and host system monitoring
//! - Application lifecycle and settings persistence
//! - Navigation and page structure
//! - Conventional commits and release workflow
//!
//! ### Phase 2 (Planned) - Container Engine Integration
//! - Docker/Podman API via Bollard
//! - Container CRUD operations
//! - Engine connection management
//!
//! ### Phase 3 (Planned) - Image & Volume Management
//! - Image listing and search
//! - Volume management with safe deletion
//!
//! ### Phase 4 (Planned) - Cloud Registry Integration
//! - Docker Hub REST API search
//! - Private registry authentication
//! - Image pull/push with progress
//! ```
//! 
//! ## Contribution Guidelines
//!
//! 1. Conventional Commits: `feat(core):`, `fix(runtime):`, `docs(docu):`, etc.
//! 2. Code Style: Run `cargo fmt --all -- --check` before committing
//! 3. Testing: Run `cargo test` - all tests must pass
//! 4. No fake data: Never invent container/volume/image data
//! 5. Branch policy: Use feature/bug/fix/perf branches; never force-push
//! 6. Release process: Follow RELEASE_PROCESS.md for alpha releases
//!
//! ## License
//!
//! Copyright (c) 2024 Himanshu Gupta
//!
//! Licensed under the MIT License (MIT - see LICENSE.txt)
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.
//```