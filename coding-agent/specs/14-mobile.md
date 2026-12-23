# Step 14: the phone companion

Step 14 is v0.1.1 work. v0.1.0 has no phone app and no sync ([design section 18.1][s18.1]).

## 1. Outcome

The user pairs their phone with the desktop by scanning a QR code once. On the phone they swipe through new scored jobs as cards, keep or skip, with no network if need be. When the phone and the desktop share a Wi-Fi network, or while both are connected to the optional sync server ([R14.14][R14.14]), the decisions reach the desktop: a kept job starts its application the way Apply with referral does, a skipped one goes to Trash. The desktop stays the only source of truth.

## 2. Scope

**In.** The desktop's companion listener (off by default), QR pairing with a pinned TLS certificate, mDNS discovery, 1 paired device with Revoke, the sync call, sync through the optional sync server, the protocol crate, and the phone app: pairing, the deck, the detail view, the offline queue, the sync report, a demo mode for store review.

**Out.** Per [design section 19][brief], the companion is swipe triage only. The old app design's settings sync both ways, the up-swipe to "Seeking referral", undo after generation starts, push notifications, and applying on swipe ([`docs/internal/mobile-companion.md` sections 6.3][mobilecompanion-6.3], 5.1, 9) are not carried. Each is a row of [`spec.md`][spec], D128 to D132, due when a user asks for it after using the deck.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [`docs/internal/mobile-companion.md` sections 4][mobilecompanion-4] to 6, 8, 11 | The listener as its own API (MC-R3, MC-R4); QR pairing with a self-signed certificate, its SHA-256 fingerprint, a 2-minute pairing code and a long-lived device token stored only as a hash (MC-R5, MC-R6); mDNS as `_findsyoujobs._tcp` and the platform permissions (MC-C2); the deck of the top 200 active jobs by score (MC-R9); the phone never sends generate flags (MC-R8); store review needs a demo mode (MC-C3); Apache-2.0 for the phone app because GPL-family licenses and the App Store terms conflict (MC-R18, the VLC precedent) |
| [design section 19][brief] "Mobile companion" | The narrower first version: cards to the phone, an append-only list of keep or skip decisions back, the desktop's own earlier action wins |

The phone app lives in its own repo, [`findsyoujobs-mobile`](https://github.com/SrinivasRavi/findsyoujobs-mobile), Apache-2.0 (maintainer, 2026-10-18). It holds only a license, a README and docs (Fact, `gh api`, 2026-10-18).

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r14-1"></a>R14.1 | The companion listener exists only while "Phone companion" is on in Settings; off means no socket | Requirement, MC-R3 |
| <a id="r14-2"></a>R14.2 | The listener serves only the companion API (`/companion/v1/pair`, `/companion/v1/sync`); no other action is reachable through it | Requirement, MC-R4 |
| <a id="r14-3"></a>R14.3 | Pairing: the desktop shows a QR code with its addresses, port, certificate fingerprint, a pairing code (valid 2 minutes or until the dialog closes) and the protocol version; the phone pins the fingerprint, presents the code, and gets a device token the desktop stores only as a hash | Requirement, MC-R5 |
| <a id="r14-4"></a>R14.4 | Every request after pairing runs over TLS to the pinned fingerprint and carries the device token. 1 paired phone; pairing another revokes the first | Requirement, MC-R5, MC-R6 |
| <a id="r14-5"></a>R14.5 | The desktop advertises `_findsyoujobs._tcp` over mDNS while the listener runs; the phone tries mDNS, then the last address that worked, then the QR's addresses | Requirement, MC-C2 |
| <a id="r14-6"></a>R14.6 | The deck is the top 200 active scored jobs with no application and not trashed, each card holding job id, title, company, location, workplace, salary, score and label, 1 reason, and the posting text | Requirement, [design section 19][brief], MC-R9 |
| <a id="r14-7"></a>R14.7 | The phone works offline: it keeps the last deck and a queue of decisions (job id, keep or skip, time) in local storage | Requirement, [design section 19][brief] |
| <a id="r14-8"></a>R14.8 | Sync sends the queue and gets a fresh deck. The desktop applies each decision in time order: keep runs `jobs.apply` the way Apply with referral does, with the candidate's own document settings (the phone sends no flags), and skip trashes it. When the desktop acted on that job after the deck was built, the desktop's action stands and the decision is reported as skipped | Requirement, [design section 19][brief], MC-R8. Keep takes Apply with referral's path because that is Discover's primary button (maintainer, 2026-12-15, the screen review, round 2, which replaced Save job with the 2 apply buttons) |
| <a id="r14-9"></a>R14.9 | The phone shows a sync report: applied, skipped because the desktop acted, and dropped because the job no longer exists | Requirement, MC-R10's report |
| <a id="r14-10"></a>R14.10 | Sync refuses a protocol version mismatch with "Update the desktop app" or "Update the phone app" | Requirement, MC-R19 |
| <a id="r14-11"></a>R14.11 | A demo mode with a fixture deck, reachable from the pairing screen, exercises every gesture and screen without a desktop | Requirement, MC-C3 |
| <a id="r14-12"></a>R14.12 | The phone app ships in the 13 desktop languages | Decision taken by the agent: the strings are few, and the desktop's translation files already exist (Python MC-D6 left it open) |
| <a id="r14-13"></a>R14.13 | The phone app's code lives in `findsyoujobs-mobile`, Apache-2.0, sharing only the MIT `companion_protocol` crate with this repo | Decision, maintainer 2026-10-18 |
| <a id="r14-14"></a>R14.14 | Away from the desktop's Wi-Fi, the phone and the desktop sync through the optional sync server. Each device keeps 1 connection to the server while it runs. The server stores no record: it passes a record only while both devices are connected, and a swipe made while the desktop is off waits on the phone until the desktop connects (maintainer, 2026-12-22). Pairing on the same Wi-Fi works without the server | Decision, maintainer, 2026-12-14 ([design section 18][q-mobile-sync]) |
| <a id="r14-15"></a>R14.15 | Each device writes only its own records: the phone appends swipe records, and the desktop writes the job list | Requirement, [design section 13.2][s13.2] |
| <a id="r14-16"></a>R14.16 | Each swipe record has a unique id, and the desktop applies an id once, over both routes and after a retry. A swipe on a closed job is marked stale on the phone | Requirement, [design section 13.2][s13.2] |
| <a id="r14-17"></a>R14.17 | Every record the server relays is encrypted end to end with the pairing key, so the server stores nothing it can read | Decision, maintainer, 2026-12-14 ([design section 18][q-mobile-sync]) |

## 5. Design

### 5.1 Crates

- `crates/companion_protocol` (MIT, so both an AGPL desktop and an Apache-2.0 phone app can link it): the pair request and response, the sync request and response, the card, the decision, the report, the version. Serde types only.
- `crates/companion` (AGPL, in the desktop): the listener (a small TLS HTTP server on its own task, only while on), certificate generation (a self-signed certificate kept in the keychain), mDNS, pairing, token hashing (SHA-256 with a per-install salt), the sync handler calling the same actions the desktop uses (`jobs.apply`, `jobs.trash`).

The listener is the 1 HTTP server a release build holds, and only while the user turns it on; [design section 19][brief]'s architecture names this exception ("the phone talks to it only during a sync").

### 5.2 Migration 0012 (desktop)

```sql
CREATE TABLE companion_devices (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  token_hash TEXT NOT NULL,
  paired_at  INTEGER NOT NULL,
  last_seen_at INTEGER,
  revoked_at INTEGER
);

CREATE TABLE companion_decisions (           -- the append-only log the phone sends
  id          TEXT PRIMARY KEY,
  device_id   TEXT NOT NULL REFERENCES companion_devices(id),
  job_id      TEXT,                          -- no FK: the job may be gone; the report says so
  decision    TEXT NOT NULL CHECK (decision IN ('keep','skip')),
  decided_at  INTEGER NOT NULL,
  deck_built_at INTEGER NOT NULL,
  outcome     TEXT NOT NULL CHECK (outcome IN ('applied','desktop_acted','job_gone')),
  synced_at   INTEGER NOT NULL
);
CREATE INDEX ix_companion_decisions_job ON companion_decisions (job_id);

ALTER TABLE settings ADD COLUMN companion_enabled INTEGER NOT NULL DEFAULT 0 CHECK (companion_enabled IN (0,1));
```

"The desktop acted after the deck was built" is a query: the job's `trashed_at`, its application's `saved_at`, or an `application_events` row later than `deck_built_at`.

### 5.3 The phone app

Tauri 2's iOS and Android targets ([design section 19][brief]), a small React UI (the deck, the detail, pairing, the report, demo mode) in the design's tokens ([`ui.md` section 3][ui-3]), local SQLite for the deck and the queue, the OS keystore for the token and the fingerprint, the camera for the QR scan. Its code lives in `findsyoujobs-mobile` ([R14.13][R14.13]).

### 5.4 Desktop actions and UI

| Action | Cost, reversibility | What it does |
|---|---|---|
| `companion.status` | Free, Read | On or off, the paired device, last sync |
| `companion.enable`, `companion.disable` | Free, ReversibleWrite | [R14.1][R14.1] |
| `companion.pairing_code` | Free, Read | The QR payload, valid 2 minutes |
| `companion.revoke` | Free, ReversibleWrite | Revokes the device |

Settings, Data gains "Phone companion": the switch with 1 line on the firewall prompt the OS will show; the QR dialog (`sm`); the paired device with its last sync and Revoke.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| With the switch off, nothing listens on any port (the test lists the process's sockets) | Rust integration | [R14.1][R14.1] |
| Any path but the 2 companion routes returns 404; a desktop action name in a request body is refused | Rust integration | [R14.2][R14.2] |
| Pairing: the right code and fingerprint pair; an expired code, a reused code and a wrong fingerprint fail; a second pairing revokes the first; the database holds no raw token | Rust integration | [R14.3][R14.3], [R14.4][R14.4] |
| mDNS advertises while on and stops when off | Rust integration | [R14.5][R14.5] |
| The deck: top 200 active scored jobs, none with an application and none trashed, fields per [R14.6][R14.6] | Rust integration | [R14.6][R14.6] |
| Sync of 50 decisions with every outcome: applied keep, applied skip, the desktop acted later, the job purged | Rust integration | [R14.8][R14.8], [R14.9][R14.9] |
| A version mismatch gives the right message on each side | Rust integration | [R14.10][R14.10] |
| The phone app: pairing, the deck, a swipe each way, offline queueing, the report, demo mode, Arabic; screenshots on an iOS simulator and an Android emulator | Tauri mobile tests in CI (macOS runner for iOS) | [R14.7][R14.7], [R14.11][R14.11], [R14.12][R14.12] |
| Server sync against a local sync server: 1 swipe sent over both routes applies once; a retry applies once; a swipe on a closed job goes stale; a corrupt or truncated record is skipped and reported; the server's stored bytes hold no plain job text; a revoked device reads nothing new | Rust integration | [R14.14][R14.14] to [R14.17][R14.17] |
| The desktop is off while the phone swipes: the server stores nothing, the phone keeps the swipes, and they apply once when the desktop connects | Rust integration with a local sync server | [R14.14][R14.14] |
| Live: the maintainer's phone pairs on their home Wi-Fi, swipes 20 jobs offline, syncs, and the desktop's Discover and Applications match | live, the maintainer | [design section 19][brief] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T14.1 | [Q-MOBILE-SYNC][q-mobile-sync] is answered: QR pairing on the same Wi-Fi, and the end to end encrypted sync server ([R14.14][R14.14]) | Step 13 | The answer is in [design section 18.1][s18.1] |
| T14.2 | `crates/companion_protocol` (MIT) | T14.1 | Types compile in both licences' builds |
| T14.3 | `crates/companion`: listener, certificate, mDNS, pairing, sync; migration 0012 | T14.2 | The desktop tests pass |
| T14.4 | Settings, Data's Phone companion; 13 languages | T14.3 | Screenshots, axe clean |
| T14.5 | The phone app in `findsyoujobs-mobile`: pairing, deck, offline queue, report, demo mode | T14.2 | The mobile tests pass on both simulators |
| T14.6 | TestFlight and an APK on the release host | T14.5; the maintainer's Apple and Google accounts | Installable builds |
| T14.7 | The live sync on the maintainer's phone; rows D128 to D132 of [`spec.md`][spec] updated with what the live use found | T14.6; the maintainer | Recorded; D128 to D132 current |
| T14.8 | Sync through the sync server, on both the desktop and the phone | T14.3, T14.5 | The server sync tests pass; a live sync away from home is recorded |

## 8. Exit check

1. [Section 6][s6] passes on CI.
2. The live syncs, on the home network and through the sync server, are recorded.
3. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
4. [`talk.md`][talk] names the first release candidate ([design section 19][brief] done bar, "Running both apps") as next.

<!-- link targets -->
[R14.1]: 14-mobile.md#r14-1
[R14.10]: 14-mobile.md#r14-10
[R14.11]: 14-mobile.md#r14-11
[R14.12]: 14-mobile.md#r14-12
[R14.13]: 14-mobile.md#r14-13
[R14.14]: 14-mobile.md#r14-14
[R14.17]: 14-mobile.md#r14-17
[R14.2]: 14-mobile.md#r14-2
[R14.3]: 14-mobile.md#r14-3
[R14.4]: 14-mobile.md#r14-4
[R14.5]: 14-mobile.md#r14-5
[R14.6]: 14-mobile.md#r14-6
[R14.7]: 14-mobile.md#r14-7
[R14.8]: 14-mobile.md#r14-8
[R14.9]: 14-mobile.md#r14-9
[brief]: ../docs/design/product-and-build.md#19-the-build
[mobilecompanion-4]: ../../../finds-you-jobs/docs/internal/mobile-companion.md#4-pairing-and-transport
[mobilecompanion-6.3]: ../../../finds-you-jobs/docs/internal/mobile-companion.md#63-settings
[q-mobile-sync]: ../docs/design/README.md#181-decisions-the-maintainer-made
[s18.1]: ../docs/design/README.md#181-decisions-the-maintainer-made
[spec]: ../docs/spec.md
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[s13.2]: ../docs/design/product-and-build.md#132-the-phone-companion
[s6]: #6-tests
[talk]: ../talk.md
[ui-3]: ui.md#3-tokens
