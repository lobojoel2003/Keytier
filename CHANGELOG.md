# Changelog

All notable changes to Keytier are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Every build also
carries a build number (the CI run) and commit hash.

## [Unreleased]

## [0.1.0] - 2026-12-17

The first release of Keytier: master key planning and a key register in one open tool.

### Added

- **Floor plan editor**: draw rooms, place doors on walls, multiple floors, undo/redo, and drag staff
  roles onto the rooms and doors they need.
- **Tier planner**: turns overlapping role needs into a key hierarchy (top master → grand masters →
  masters → change keys), giving each role one key wherever the building allows and reporting roles
  that need more than one.
- **Bitting generator**: total position progression with two-step depths, the profile's depth range
  and MACS enforced on every key, growth headroom per tier, constant chambers where possible, and
  deterministic output from a seed.
- **Built-in lock profiles**: Schlage Classic, Kwikset KW1, Best A2 SFIC (operating shear line),
  Yale 6-pin, Arrow AR4 and a generic profile.
- **Checks**: every key against every cylinder for cross-keying, depth rules, MACS, duplicate bittings,
  master-pin thickness, shear points per chamber, role coverage, emergency access to all interior
  doors, keys held by inactive people, overdue loans and copies cut before a rekey.
- **Lost keys**: exposure from the real pinning (including incidental access), shown on the floor plan,
  with simulated and verified rekey plans ranked by cost.
- **Key register**: people, roles, key copies, issue, return, lost, stolen, found, recut and destroy.
- **Signed receipts**: Ed25519-signed PDF key receipts that never print bittings, with verification
  in the app and the CLI.
- **Exports**: pinning chart PDF, pinning and key CSV (with spreadsheet-formula neutralisation) and
  the key bitting array.
- **Audit log**: SHA-256 hash-chained history of every register change, with verification.
- **Encrypted registers**: `.keytier` files sealed with Argon2id and XChaCha20-Poly1305; the desktop
  keeps the derived key in the native process and auto-locks after inactivity.
- **Desktop app** for Windows, macOS and Linux (Tauri 2), opening `.keytier` files by double-click.
- **`keytier` CLI**: sample, new, info, profiles, propose, check, chart, lost, receipt,
  verify-receipt, audit, export and import.
- **Web demo**: the same engine compiled to WebAssembly, running entirely in the browser.
- Build number, commit and build date in `keytier --version` and the app's About section.

[Unreleased]: https://github.com/lobojoel2003/Keytier/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/lobojoel2003/Keytier/releases/tag/v0.1.0
