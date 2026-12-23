# ADR 0003: The store crate and the keychain crate

Status: Decided by the agent from measured prototypes, 2026-12-23. The maintainer can reverse it until step 2's store pull request merges.

## Decision

The store is rusqlite 0.44 with its `bundled` and `cache` features. 1 writer thread owns the read-write connection, and 1 reader thread owns a read-only connection in WAL mode ([spec 02 R2.1][r2-1]). Every commit runs with `synchronous=FULL`, `fullfsync=ON` and `checkpoint_fullfsync=ON`.

Secrets go through `keyring-core` 1 and 1 store crate per OS:

- macOS: `apple-native-keyring-store` 1 with its `keychain` feature, the login keychain.
- Windows: `windows-native-keyring-store` 1, the Credential Manager.
- Linux: `dbus-secret-service-keyring-store` 1 with its `crypto-rust` feature, a Secret Service such as GNOME Keyring or KWallet. It runs without the `vendored` feature, because Tauri's `tao` already links the system libdbus.

No secret has a second place to live. On a computer with no keychain, the app runs, and each save of a secret fails with `keychain_unavailable` ([spec 02 R2.19][r2-19]).

## Why

The prototypes ran on an Apple M4 Pro against the app at commit 8a23e4e, with Rust 1.100.1 ([prototype evidence][ev]).

| Measure | rusqlite 0.44 | sqlx 0.9.1 |
|---|---|---|
| Bytes added to the stripped release app | 1,794,064 | 2,591,408 |
| Crates in the library's tree, itself included | 17 | 93, or 111 with its macros |
| Clean debug build of the library, 4 jobs | 3.4 s | 9.6 s |
| Clean release build of the library, 4 jobs | 13.8 s | 21.3 s |
| Median commit, `synchronous=FULL` with `fullfsync` | 4.121 ms | 4.083 ms |
| 10,000 rows in 1 transaction | 144.6 ms | 331.0 ms |

- rusqlite's calls block, which is the shape of R2.1's writer and reader threads. sqlx's SQLite driver also runs each connection on its own worker thread, so its async calls add a tokio layer over the same model.
- The 2 crates can't share 1 build. Each links its own `libsqlite3-sys`, and Cargo refused the pair.
- Both rolled back a transaction whose job panicked, and both took the next write.
- On macOS, `fsync` leaves the data in the drive's cache. Only `F_FULLFSYNC` survives a power cut, so `fullfsync=ON` is the setting that keeps a committed row. Each commit then costs about 4 ms. `synchronous=NORMAL` commits in 0.048 ms and can lose the last commits on a power cut.
- Through 1 thread, a page read of 50 runs waited 19.0 ms behind 10,000 rows in 1 transaction and 182.7 ms behind 100,000 rows. A read-only connection on its own thread served 2,507 and 15,360 reads during those writes, with a p99 of 0.025 ms and 0.027 ms. The writes took 36.3 ms and 247.0 ms with those reads beside them ([reader run][ev-reader]). So reads get their own thread, and a write job writes at most 10,000 rows in 1 transaction.

| Measure | `keyring-core` and its stores | `keyring` 4.2.0 |
|---|---|---|
| Crates added to the app on Linux | 21 | 54 |
| Crates added on macOS | 4 | 5 |
| Crates added on Windows | 3 | 4 |
| Bytes added to the stripped macOS app, in use | 70,808 | Not measured |

- `keyring` 4.2.0 is a wrapper over the same `keyring-core`, and on Linux it brings zbus and its own async runtime. The D-Bus store uses the `dbus` crate 0.9.12 that `tao` already links.
- On macOS the store set, read and deleted an entry, and a read after the delete gave `NoEntry`. On Linux it worked only with a session bus and an unlocked keyring. With no bus, or no Secret Service, or a locked keyring with no default collection, it failed with 3 different errors. So the app must name each cause plainly.

## What this closes

This ADR picks the crates for [spec 02 section 5.1][s5.1] and [section 5.6][s5.6]. It also rules out a second store for secrets, such as a protected file, on a computer with no keychain ([R2.19][r2-19]). [`AGENTS.md` rule 1][agents] allows no fallback, and the canvas says the passwords live in the keychain, "never the app's database and never a log" ([`ui.md` section 4.11][ui-settings]).

## Risks

- A candidate on a Linux desktop with no Secret Service can't save an API key or a site password. They can still pick a model through a command-line tool that keeps its own sign-in ([spec 03][spec03]).
- Each commit costs about 4 ms on the writer thread, so it runs at most about 250 commits a second. A step that writes many rows writes them in transactions of up to 10,000 rows.
- Windows, Linux and the keychain stores off macOS are measured only by crate count here. Step 2's secrets pull request runs the round trip on all 3 CI legs.
- 1 owner, `brotskydotcom`, publishes `keyring-core`, its 3 stores and `dbus-secret-service`. `keyring-core` holds 3,250 lines, and the macOS, Windows and Linux stores hold 1,912, 1,366 and 1,654 ([line counts][ev]). The app's code behind them is about 20 lines in 3 functions of `secrets.rs`. If the owner stops, the crates keep working, because they call stable OS APIs. A swap touches only `secrets.rs`: on macOS `security-framework` 3.7 directly, which the macOS store wraps and which has 2 owners and 522,788,872 downloads, on Linux `dbus-secret-service` or the `secret-service` crate, and on Windows a copy of the 1,366-line store in our tree, because the Credential Manager calls in `windows-sys` need `unsafe`.

[ev]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/README.md
[ev-reader]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/reader-connection.txt
[r2-1]: ../specs/02-store-and-runner.md#r2-1
[r2-19]: ../specs/02-store-and-runner.md#r2-19
[s5.1]: ../specs/02-store-and-runner.md#51-the-store
[s5.6]: ../specs/02-store-and-runner.md#56-secrets
[agents]: ../AGENTS.md#1-write-plainly
[ui-settings]: ../specs/ui.md#411-settings
[spec03]: ../specs/03-llm.md
