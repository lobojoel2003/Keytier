# Security policy

Keytier stores information that can be used to cut working keys. We take reports seriously.

## Reporting a vulnerability

Please **do not open a public issue**. Report privately through
[GitHub security advisories](https://github.com/lobojoel2003/Keytier/security/advisories/new).
Include the version and build (`keytier --version` or Settings → About), the platform, and steps to
reproduce. Never include real bittings, pinning charts or register files.

You can expect an acknowledgement within a week. Fixes are released as patch versions and credited
in the changelog unless you prefer otherwise.

## Supported versions

Only the latest release receives security fixes.

## Threat model

Keytier protects a register **at rest** and **from tampering**:

| Asset | Protection |
| --- | --- |
| Register file (`.keytier`) | Argon2id (64 MiB, t=3, p=1) key derivation; XChaCha20-Poly1305 over the whole document with the header as associated data; fresh random nonce on every save; atomic writes with a backup |
| Passphrase / derived key | Desktop: passphrase sent once to the native process; derived key held only there and zeroised on lock or auto-lock |
| Bittings on screen | Masked by default; exports require confirmation and are labelled confidential |
| Receipts | Ed25519 signature over the receipt payload; no bittings on paper |
| History | SHA-256 hash chain over the audit log; edits or deletions are detected |

Out of scope: an attacker who controls the unlocked computer, a weak passphrase, or someone with
physical access to the locks. Keytier makes no network connections; the web demo runs entirely in
the browser and uploads nothing.

Built-in lock profiles are planning aids. Confirm all depths with the manufacturer before cutting.
