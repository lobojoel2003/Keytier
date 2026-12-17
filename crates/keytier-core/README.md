# keytier-core

The engine behind [Keytier](https://github.com/lobojoel2003/Keytier): master key
system planning and an encrypted key register, in safe Rust with no platform
dependencies (it also compiles to WebAssembly).

- **Tier planner** – turns rooms, doors and the staff roles that need them into a
  key hierarchy (top master → masters → change keys), giving each role a single
  key wherever the building allows it.
- **Bitting generator** – total position progression with two-step depths,
  manufacturer depth ranges and MACS enforced on every key, deterministic from a seed.
- **Checks** – every key against every cylinder for cross-keying, master-pin
  thickness, shear-point limits, role coverage and emergency (all interior doors) access.
- **Lost keys** – what a missing copy actually opens, and verified rekey plans
  ranked by cost.
- **Register** – copies, issues, returns, losses, with a SHA-256 hash-chained audit log.
- **Vault** – Argon2id + XChaCha20-Poly1305 encrypted `.keytier` files.
- **Receipts** – Ed25519-signed PDF key receipts that never print bittings.

```rust
use keytier_core::{check, generate, model::GenParams, sample};

let mut project = sample::building("2026-01-01T00:00:00Z");
let proposal = generate::propose(&project, &GenParams { seed: 7, ..Default::default() }, None, "now")?;
project.system = Some(proposal.system);
assert_eq!(check::check(&project, "now").stats.unintended, 0);
# Ok::<(), keytier_core::Error>(())
```

Built-in depth profiles carry commonly published values; confirm them against
the manufacturer's specifications before cutting keys.

Licensed under the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)).
