//! Writes a sample receipt and pinning chart PDF to the given directory.
//! `cargo run -p keytier-core --example render_samples -- out/`

use keytier_core::{chart, receipt, sample};

fn main() -> keytier_core::Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let now = "2026-12-17T09:00:00Z";
    let mut p = sample::demo(now)?;
    let iss = p
        .issuances
        .iter()
        .find(|i| p.copy(&i.copy_id).is_some_and(|c| c.symbol.len() >= 2))
        .map(|i| i.id.clone())
        .expect("issuance");
    let (_, pdf) = receipt::issue_receipt(&mut p, &iss, now)?;
    std::fs::write(format!("{dir}/sample-receipt.pdf"), pdf).expect("write receipt");
    std::fs::write(format!("{dir}/sample-chart.pdf"), chart::chart_pdf(&p, now)?).expect("write chart");
    println!("wrote {dir}/sample-receipt.pdf and {dir}/sample-chart.pdf");
    Ok(())
}
