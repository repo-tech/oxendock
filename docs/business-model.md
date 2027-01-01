# OxenDock business model

OxenDock follows an Open-Core approach: the local container workflows developers need remain available in the free Community edition. Commercial editions are proposals for additional productivity and organization features. They are not implemented products or purchase options today.

## Product philosophy

OxenDock is a native desktop client for an existing Docker Engine. It does not bundle or independently run an Engine. The project aims to keep local development useful without an account, subscription, or remote service requirement. Commercial work should add value around collaboration and operations without making ordinary local container work dependent on payment.

## Editions

| Edition | Indicative price | Availability | Intended users |
|---|---:|---|---|
| Community | Free | Existing core client; capabilities vary by platform and connected Engine | Individual developers and local development |
| Pro | Proposed ₹399–₹699/month | Not available for purchase; features are exploratory | Developers seeking advanced workflows and insights |
| Team | Proposed ₹1,499+/user/month | Not available for purchase; features are exploratory | Small and medium engineering teams |
| Enterprise | Custom proposal | Not available for purchase; features are exploratory | Organizations with centralized administration needs |

All prices are planning assumptions in Indian rupees, not final prices or offers. Taxes, billing periods, regional pricing, and commercial terms have not been established.

### Community — free

The intended Community scope keeps essential local container functionality free:

- Docker Engine connectivity and compatible Podman connectivity where implemented and verified.
- Container lifecycle operations.
- Image management.
- Network and volume management.
- Logs and interactive terminal.
- Basic resource monitoring and diagnostics.
- Local development workflows and core CLI functionality.

Podman support is not currently implemented as a separate adapter. The `EngineKind::Podman` enum alone does not establish compatibility. Community scope does not promise unverified platform or runtime support.

### Pro — proposed, ₹399–₹699/month

Potential additions include advanced workflows, richer diagnostics, resource insights, backup and restore, and developer productivity features. None of these are represented as an available paid edition today; each requires product design, implementation, security review, and support planning.

### Team — proposed, ₹1,499+/user/month

Potential additions include collaboration, shared project configuration, team policies, administration, and audit capabilities. These depend on a defined collaboration and data model that does not currently exist in the local client.

### Enterprise — proposed, custom pricing

Potential additions include SSO, compliance capabilities, centralized administration, organization-wide policies, enterprise audit, and support. These require a separately reviewed security and deployment architecture.

## Feature boundaries and roadmap

The current product is a native Windows-focused Docker Engine client with a local IPC daemon and CLI. The desktop client, container workflows, logs, terminal, resource views, diagnostics, and core local IPC commands exist, subject to the limits documented in the README and testing guide.

Paid-edition capabilities above are proposals. Billing, subscriptions, license checks, account management, SSO, team synchronization, backup/restore, and commercial support workflows are not currently available. No upgrade or checkout flow should imply otherwise.

## Monetization principles

- Preserve essential local container operations in Community.
- Charge only for genuinely additional, maintained capabilities.
- Publish clear edition boundaries before accepting payment.
- Avoid artificial limits that make local workflows unreliable.
- Keep the free product useful without a cloud account.
- Revisit proposed pricing with user research before making commitments.

## Licensing and commercial architecture

OxenDock is currently distributed under the MIT License; see [`../LICENSE`](../LICENSE). The project has not adopted a dual-license or commercial license. Any future paid distribution, hosted service, trademark use, third-party dependency obligations, or license change requires legal review and a clearly documented policy. Do not imply that paying changes the rights granted by the current license.

Commercial features should be separated from the local Engine client through explicit interfaces. A future service must not be required to start the app or manage a local container. Licensing and entitlement checks must fail transparently and must never disable Community functionality. No license server or billing dependency exists today.

## Privacy principles

Keep local container metadata local by default. Any future collaboration, telemetry, crash reporting, or cloud feature must document what data leaves the machine, why it is needed, how long it is retained, and how users can opt out. Never transmit container logs, environment variables, credentials, or project configuration for commercial analytics without explicit, informed consent.

## Status

This document is a product proposal, not a commercial offer. Community capabilities are subject to the project’s actual platform and live-runtime support. Pro, Team, and Enterprise are proposed and unavailable for purchase. There is no billing, subscription, or licensing system in the current repository.
