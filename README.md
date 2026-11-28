# Son Minh Anh

[![CI](https://github.com/ntrThanh/minh-anh-paint/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ntrThanh/minh-anh-paint/actions/workflows/ci.yml)
[![Release](https://github.com/ntrThanh/minh-anh-paint/actions/workflows/release.yml/badge.svg)](https://github.com/ntrThanh/minh-anh-paint/actions/workflows/release.yml)
[![Latest release](https://img.shields.io/github/v/release/ntrThanh/minh-anh-paint?sort=semver&label=latest)](https://github.com/ntrThanh/minh-anh-paint/releases/latest)
[![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-informational)](https://github.com/ntrThanh/minh-anh-paint/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-2021_edition-orange?logo=rust)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri)](https://v2.tauri.app/)
[![SQLite](https://img.shields.io/badge/SQLite-embedded-003B57?logo=sqlite)](https://www.sqlite.org/)

Son Minh Anh is an offline desktop application for running a paint retail store: product catalogue,
invoicing, printable invoices, customer statements, sales analytics, and automatic backups. It ships
as a single native executable for Windows and Linux and updates itself from GitHub Releases with
signed packages.

The user interface is in Vietnamese. All data stays on the local machine; no account, server, or
internet connection is required except to download updates.

## Table of contents

- [Features](#features)
- [Installation](#installation)
- [Architecture](#architecture)
- [Data storage](#data-storage)
- [Development](#development)
- [Database schema and migrations](#database-schema-and-migrations)
- [Release process](#release-process)
- [Automatic updates](#automatic-updates)
- [Backup and restore](#backup-and-restore)
- [Security model](#security-model)
- [Download page](#download-page)
- [License](#license)

## Features

**Products**
- Create, edit, and delete products with code, name, category, unit of measure, unit price, and stock.
- Product codes are generated automatically (`SP0001`, `SP0002`, ...).
- Instant search by code or name; export the catalogue to Excel.

**Invoices**
- Build an invoice by searching products, adjusting quantity, unit, and price per line, and applying a
  percentage discount.
- Stock is deducted on save and restored exactly when an invoice is deleted.
- Unsaved invoices are kept as a local draft, so closing the window does not lose work.
- Reuse any past invoice as a template for a new one.
- Invoice list with live filtering by text, date range, and seller; click anywhere on a row to select
  it, Shift+click to select a range.
- Export a single invoice or the filtered list to Excel.

**Printing**
- A4 invoice layout with shop header, line items, totals, amount in words (Vietnamese), payment
  details, QR image, and signature blocks.
- Every printed text element is editable in place before printing. Template fields (shop name,
  address, column titles, footer) can be saved as the default template.
- Column widths are adjustable by dragging header borders, as in a spreadsheet, and are saved with
  the template.
- Print options: font size, page margins, row height, QR image position and size, and toggles for
  payment, signature, and footer sections.
- Customer statements: print several invoices for one customer, or a single summary sheet for a
  selection of invoices.

**Dashboard and analytics**
- Dashboard with today's and this month's revenue, a seven-day revenue chart, best-selling products,
  and recent invoices. Panels can be rearranged and the layout is remembered.
- Analytics page with revenue over a chosen date range.

**Operations**
- Automatic backups every three days plus on-demand backups, each as a restorable SQLite file and a
  readable Excel workbook.
- One-click restore of any backup, and import of a database file from an older installation.
- In-app updater that verifies signatures before installing.
- Adjustable interface zoom, remembered between sessions.
- Single-instance enforcement so two windows never write to the same database.

## Installation

Download the latest version from the
[Releases page](https://github.com/ntrThanh/minh-anh-paint/releases/latest).

| Platform | File | Notes |
|---|---|---|
| Windows 10/11 (x64) | `SonMinhAnh_<version>_x64-setup.exe` | Per-user install, no administrator rights required. Supports automatic updates. |
| Linux (x86_64) | `SonMinhAnh_<version>_amd64.AppImage` | Portable. Make it executable (`chmod +x`) and run it. Supports automatic updates. |
| Debian / Ubuntu | `SonMinhAnh_<version>_amd64.deb` | Install with `sudo apt install ./SonMinhAnh_<version>_amd64.deb`. Updated through new `.deb` releases only. |

The Windows installers are not code-signed with a Microsoft certificate, so SmartScreen may show
"Windows protected your PC" on first launch. Choose **More info**, then **Run anyway**.

On Windows the installer downloads the Microsoft Edge WebView2 runtime if it is not already present.

## Architecture

The application is a Cargo workspace with two crates:

```
desktop/
├── Cargo.toml              Workspace manifest and release profile
├── core/                   sma-core: the application itself (library + headless binary)
│   ├── src/
│   │   ├── lib.rs          Startup, router, localhost host guard
│   │   ├── db.rs           SQLite schema, versioned migrations
│   │   ├── routes/         HTTP handlers: dashboard, products, bills, analytics, backup, settings, update
│   │   ├── services/       Analytics queries, backup scheduler, Excel export, UI preferences
│   │   ├── render.rs       Template environment, filters (money, vndate), static assets
│   │   ├── session.rs      CSRF tokens and flash messages
│   │   └── bin/sma-server.rs   Run the app in a regular browser without the desktop shell
│   ├── templates/          minijinja templates (HTML)
│   ├── static/             CSS and JavaScript
│   └── tests/              End-to-end tests and fixtures
└── src-tauri/              Desktop shell: window, updater, installer configuration
    ├── src/main.rs
    └── tauri.conf.json
docs/
└── index.html              Public download page (GitHub Pages)
.github/workflows/
├── ci.yml                  Tests on every push and pull request
└── release.yml             Build, sign, and publish on version tags
```

At startup the Tauri shell opens the data directory, starts the `sma-core` HTTP server on
`127.0.0.1:47391`, and points a native WebView window at it (WebView2 on Windows, WebKitGTK on
Linux). Templates and static files are embedded in the binary at compile time, so the installed
application is a single self-contained executable.

Main dependencies: [axum](https://github.com/tokio-rs/axum) (HTTP),
[rusqlite](https://github.com/rusqlite/rusqlite) with bundled SQLite,
[minijinja](https://github.com/mitsuhiko/minijinja) (templates),
[rust_xlsxwriter](https://github.com/jmcnamara/rust_xlsxwriter) (Excel export),
[Tauri 2](https://v2.tauri.app/) with the updater, dialog, and single-instance plugins.

## Data storage

User data is stored outside the installation directory, so reinstalling or updating never touches it.

| Platform | Location |
|---|---|
| Windows | `%APPDATA%\SonMinhAnh\` |
| Linux | `~/.local/share/SonMinhAnh/` |

The directory contains:

- `minhanh.db` - the SQLite database (WAL mode).
- `backup/` - automatic and manual backups (`.db` and `.xlsx`), plus safety copies made before
  restores, imports, and updates.

## Development

### Prerequisites

- Rust stable toolchain (`rustup`)
- Node.js LTS (only to run the Tauri CLI through `npx`)
- Linux only, for the desktop shell:

  ```bash
  sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev
  ```

### Run the tests

```bash
cd desktop
cargo test -p sma-core
```

The suite covers the full invoice flow on a fresh database, stock accounting, backup naming and
cleanup, the update error path, and opening a database created by the previous Python release
(`core/tests/fixtures/legacy_python.db`).

### Run in a browser (fastest iteration loop)

```bash
cd desktop
cargo run -p sma-core --bin sma-server -- <data-dir> [port]
```

Then open `http://127.0.0.1:47391`. If `<data-dir>` is omitted, a new empty database is created
in `./data`. To work against the real desktop data, pass its path, for example
`~/.local/share/SonMinhAnh`. Do not run the server and the desktop application against the same
data directory at the same time.

### Run the desktop application

```bash
cd desktop
npx @tauri-apps/cli@^2 dev
```

### Build installers locally

```bash
cd desktop
npx @tauri-apps/cli@^2 build
```

Bundles are written to `desktop/target/release/bundle/`. Local builds are unsigned for updates
unless `TAURI_SIGNING_PRIVATE_KEY` is set in the environment.

### Second installation on the same machine

`src-tauri/tauri.second.conf.json` builds a separate copy, `SonMinhAnh2`, that installs and runs
side by side with the main application. Because it has its own identifier and product name, it
gets its own:

- data directory (`%APPDATA%\SonMinhAnh2\` on Windows, `~/.local/share/SonMinhAnh2/` on Linux)
- install directory and Start menu entry
- single-instance lock
- local port (47392 instead of 47391)

It does not update itself, because the update channel only publishes the main application.
Install a newer build of it over the existing one to update it.

```bash
cd desktop
npx @tauri-apps/cli@^2 build --config src-tauri/tauri.second.conf.json
```

To publish the Windows installer, run the **Build bản phụ** workflow (Actions > Run workflow).
It uploads `SonMinhAnh2-setup.exe` to the `ban-phu` pre-release, which never becomes the latest
release, so the main application's update channel is unaffected. Customers download it from:

https://github.com/ntrThanh/minh-anh-paint/releases/download/ban-phu/SonMinhAnh2-setup.exe

## Database schema and migrations

`core/src/db.rs` defines the schema and a `SCHEMA_VERSION` stored in `PRAGMA user_version`.
On startup the application applies missing migrations and then records the new version.

Rules for schema changes:

1. Only add tables or columns (`ADDED_COLUMNS`). Never rename or drop.
2. Increment `SCHEMA_VERSION`.
3. An older build that opens a database with a higher version refuses to start instead of writing
   to a schema it does not understand.

## Release process

### One-time setup: update signing key

Every release is signed. Installed applications only accept packages signed with the matching key.

1. Generate a key pair and keep the private key and password somewhere safe. If either is lost,
   existing installations can no longer be updated.

   ```bash
   npx @tauri-apps/cli@^2 signer generate -w ~/.tauri/son-minh-anh.key
   ```

2. Put the contents of `~/.tauri/son-minh-anh.key.pub` in `plugins.updater.pubkey` in
   `desktop/src-tauri/tauri.conf.json`.
3. Add two repository secrets under **Settings > Secrets and variables > Actions**:
   - `TAURI_SIGNING_PRIVATE_KEY`: contents of `~/.tauri/son-minh-anh.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the key password

   With the GitHub CLI:

   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/son-minh-anh.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
   ```

### Publishing a version

```bash
git tag v2.1.0
git push origin v2.1.0
```

The `Release` workflow then:

1. Runs the test suite.
2. Creates a draft GitHub Release for the tag, or reuses an existing draft when re-run.
3. Builds Windows and then Linux sequentially, setting the application version from the tag,
   signing the update packages, and merging both platforms into a single `latest.json`.
4. Verifies that `latest.json` lists both platforms, then publishes the release as latest.

Release assets:

- `SonMinhAnh_<version>_x64-setup.exe` and `.sig`
- `SonMinhAnh_<version>_amd64.AppImage` and `.sig`
- `SonMinhAnh_<version>_amd64.deb` and `.sig`
- `latest.json` (update manifest)

Customers never see a partially built release, because it stays a draft until every platform is
uploaded and verified.

## Automatic updates

The application checks
`https://github.com/ntrThanh/minh-anh-paint/releases/latest/download/latest.json`. When the user
chooses to update, it:

1. Runs `PRAGMA integrity_check` on the database and writes a backup named
   `truoc_cap_nhat_<version>_<timestamp>.db`.
2. Downloads the new package and verifies its signature against the embedded public key.
3. Installs it (silent NSIS installer on Windows, in-place AppImage replacement on Linux) and
   relaunches.

Updates are enabled for the Windows installer and the Linux AppImage. They are disabled for `.deb`
installs and development builds.

## Backup and restore

- A backup runs automatically every three days, and on demand from the Backup page.
- Each backup produces a `.db` file (complete and restorable) and an `.xlsx` workbook (products,
  invoices, invoice lines, and monthly revenue) for reading in a spreadsheet application.
- The 30 most recent `.db` backups are kept; older ones are removed automatically.
- Restoring a backup, or importing a database from another installation, first saves the current
  database to `backup/`, so either operation can be undone.

Copy the `backup` folder to external storage on a regular schedule. Backups on the same disk do
not protect against disk failure.

## Security model

The application is single-user and local-only by design.

- The HTTP server binds to `127.0.0.1` only and rejects requests whose `Host` header is not
  `127.0.0.1` or `localhost`, which blocks DNS-rebinding attacks from web pages.
- State-changing requests require a CSRF token held in an `HttpOnly`, `SameSite=Strict` cookie.
- Backup file downloads and restores validate file names to prevent path traversal.
- Imported and restored databases are validated before use and integrity-checked after they replace
  the current data; if the check fails, the previous data is put back automatically.
- Update packages are verified with a minisign signature before installation.

## Download page

`docs/index.html` is a standalone download page. It detects the visitor's operating system,
fetches the latest release from the GitHub API, links directly to the matching installer, and
shows step-by-step installation instructions after the download starts.

To publish it with GitHub Pages: **Settings > Pages > Deploy from a branch**, branch `main`,
folder `/docs`.

## License

This repository does not include an open-source license. All rights are reserved by the owner.
