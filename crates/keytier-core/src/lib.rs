//! # keytier-core
//!
//! The engine behind Keytier: plans master key hierarchies from a building's
//! rooms, doors and staff roles; generates bittings by total position
//! progression under a manufacturer's depth rules; checks every key against
//! every cylinder for cross-keying; finds what a lost key exposes and the
//! smallest rekey that closes the gap; and keeps an encrypted, audited
//! register of who holds which key, with Ed25519-signed PDF receipts.
//!
//! ```
//! use keytier_core::{sample, generate, check, model::GenParams};
//!
//! let mut project = sample::building("2026-01-01T00:00:00Z");
//! let proposal = generate::propose(&project, &GenParams { seed: 7, ..Default::default() }, None, "now").unwrap();
//! project.system = Some(proposal.system);
//! let report = check::check(&project, "now");
//! assert_eq!(report.stats.unintended, 0); // no key opens a door outside its branch
//! ```

#![forbid(unsafe_code)]
#![warn(missing_debug_implementations)]

pub mod api;
pub mod audit;
pub mod bitting;
pub mod chart;
pub mod check;
mod error;
pub mod generate;
pub mod lost;
pub mod model;
pub mod pdf;
pub mod planner;
pub mod profile;
pub mod receipt;
pub mod register;
pub mod rng;
pub mod sample;
pub mod shear;
pub mod time;
pub mod vault;

pub use bitting::Bitting;
pub use error::{Error, Result};
pub use model::Project;

/// Crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
