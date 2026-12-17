//! Pinning chart exports (CSV and PDF). These contain bittings: treat every
//! export as confidential.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::generate::progression;
use crate::model::Project;
use crate::pdf::{self, Document, Font, Rgb};
use crate::shear::{PinStack, pin_stacks};
use crate::time::date_part;
use crate::{Error, Result};

/// Key bitting array: the TMK and the progression depths per chamber.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kba {
    pub tmk: Vec<u8>,
    /// For each chamber, the depths keys may use there (TMK depth excluded).
    pub progressions: Vec<Vec<u8>>,
    /// Tier index (1-based) that progresses each chamber; 0 = constant.
    pub tier_of_chamber: Vec<u8>,
}

/// Pinning for one door.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoorPinning {
    pub door_id: String,
    pub door: String,
    pub room: String,
    pub key_symbol: String,
    pub stacks: Vec<PinStack>,
}

/// Build the key bitting array.
pub fn kba(p: &Project) -> Result<Kba> {
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
    let tmk = sys.nodes[0].bitting.0.clone();
    let progressions = tmk.iter().map(|&t| progression(&sys.profile, t)).collect();
    let mut tier_of_chamber = vec![0u8; tmk.len()];
    for (k, l) in sys.levels.iter().enumerate() {
        for &pos in &l.positions {
            if let Some(t) = tier_of_chamber.get_mut(pos as usize) {
                *t = k as u8 + 1;
            }
        }
    }
    Ok(Kba { tmk, progressions, tier_of_chamber })
}

/// Pinning for every keyed door, in plan order.
pub fn pinning(p: &Project) -> Result<Vec<DoorPinning>> {
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
    Ok(p.doors
        .iter()
        .filter_map(|d| {
            let cyl = sys.cylinder(&d.id)?;
            let room = d.room_id.as_deref().and_then(|r| p.room(r)).map(|r| r.name.clone()).unwrap_or_default();
            Some(DoorPinning {
                door_id: d.id.clone(),
                door: d.label(),
                room,
                key_symbol: sys.node(&cyl.node_id).map(|n| n.symbol.clone()).unwrap_or_default(),
                stacks: pin_stacks(sys, cyl),
            })
        })
        .collect())
}

fn csv_field(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

fn stack_text(s: &PinStack) -> String {
    let mut t = format!("B{}", s.bottom);
    for m in &s.masters {
        let _ = write!(t, "+M{m}");
    }
    t
}

/// Key list as CSV.
pub fn keys_csv(p: &Project) -> Result<String> {
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
    let mut out = String::from("symbol,name,tier,parent,bitting,reserved\n");
    for n in &sys.nodes {
        let parent = n.parent.as_deref().and_then(|x| sys.node(x)).map(|x| x.symbol.clone()).unwrap_or_default();
        let _ = writeln!(
            out,
            "{},{},{},{},{},{}",
            csv_field(&n.symbol),
            csv_field(&n.name),
            n.level,
            csv_field(&parent),
            n.bitting,
            n.reserved
        );
    }
    Ok(out)
}

/// Pinning chart as CSV: one row per door, one column per chamber.
pub fn pinning_csv(p: &Project) -> Result<String> {
    let rows = pinning(p)?;
    let pins = p.system.as_ref().map(|s| s.params.pins as usize).unwrap_or(0);
    let mut out = String::from("door,room,keyed_to");
    for i in 1..=pins {
        let _ = write!(out, ",chamber_{i}");
    }
    out.push('\n');
    for r in rows {
        let _ = write!(out, "{},{},{}", csv_field(&r.door), csv_field(&r.room), csv_field(&r.key_symbol));
        for s in &r.stacks {
            let _ = write!(out, ",{}", stack_text(s));
        }
        out.push('\n');
    }
    Ok(out)
}

const INK: Rgb = (0.07, 0.10, 0.17);
const MUTED: Rgb = (0.38, 0.42, 0.50);
const RED: Rgb = (0.75, 0.13, 0.13);
const NAVY: Rgb = (0.06, 0.11, 0.22);
const LINE: Rgb = (0.85, 0.87, 0.90);
const ZEBRA: Rgb = (0.965, 0.97, 0.98);

/// Full chart as PDF: summary, key bitting array, key list, pinning.
pub fn chart_pdf(p: &Project, now: &str) -> Result<Vec<u8>> {
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
    let kba = kba(p)?;
    let rows = pinning(p)?;
    let pins = sys.params.pins as usize;
    let mut doc = Document::new();
    doc.info("Title", &format!("Pinning chart — {}", p.meta.name));
    doc.info("Subject", "CONFIDENTIAL master key system chart");
    let (l, r) = (40.0, pdf::LETTER_W - 40.0);
    let mut page_no = 0;
    let header = |doc: &mut Document, page_no: &mut u32| -> f64 {
        *page_no += 1;
        let pg = doc.page();
        pg.fill_rect(0.0, 0.0, pdf::LETTER_W, 54.0, NAVY);
        pg.text(l, 24.0, 9.0, Font::Bold, (0.79, 0.58, 0.20), "KEYTIER · PINNING CHART");
        pg.text(l, 42.0, 13.0, Font::Bold, (1.0, 1.0, 1.0), &p.meta.name);
        pg.text_right(r, 24.0, 9.0, Font::Bold, (1.0, 0.55, 0.55), "CONFIDENTIAL — CONTAINS KEY BITTINGS");
        pg.text_right(
            r,
            42.0,
            9.0,
            Font::Regular,
            (0.8, 0.84, 0.9),
            &format!("Revision {} · {} · page {page_no}", sys.revision, date_part(now)),
        );
        78.0
    };
    let mut y = header(&mut doc, &mut page_no);
    {
        let pg = doc.pages.last_mut().expect("page");
        let summary = [
            ("Profile", sys.profile.name.clone()),
            ("Chambers", format!("{pins} · MACS {} · {}-step progression", sys.profile.macs, sys.profile.step)),
            (
                "Keys / cylinders",
                format!(
                    "{} keys · {} cylinders · {} tiers",
                    sys.nodes.len(),
                    sys.cylinders.len(),
                    sys.levels.len() + 1
                ),
            ),
            ("Top master", format!("{}  {}", sys.nodes[0].symbol, sys.nodes[0].bitting)),
        ];
        for (k, v) in summary {
            pg.text(l, y, 8.0, Font::Bold, MUTED, &k.to_uppercase());
            pg.text(l + 110.0, y, 10.0, if k == "Top master" { Font::Mono } else { Font::Regular }, INK, &v);
            y += 16.0;
        }
        y += 10.0;
        pg.text(l, y, 10.0, Font::Bold, INK, "Key bitting array");
        y += 16.0;
        let cw = 46.0;
        pg.text(l, y, 8.0, Font::Bold, MUTED, "CHAMBER");
        for i in 0..pins {
            pg.text(l + 90.0 + i as f64 * cw, y, 8.0, Font::Bold, MUTED, &format!("{}", i + 1));
        }
        y += 14.0;
        pg.text(l, y, 9.0, Font::Regular, INK, "Tier");
        for (i, t) in kba.tier_of_chamber.iter().enumerate() {
            pg.text(
                l + 90.0 + i as f64 * cw,
                y,
                9.0,
                Font::Regular,
                INK,
                &if *t == 0 { "const".to_string() } else { format!("T{t}") },
            );
        }
        y += 14.0;
        pg.text(l, y, 9.0, Font::Regular, INK, "TMK");
        for (i, d) in kba.tmk.iter().enumerate() {
            pg.text(l + 90.0 + i as f64 * cw, y, 10.0, Font::Mono, RED, &d.to_string());
        }
        y += 14.0;
        let rows_n = kba.progressions.iter().map(Vec::len).max().unwrap_or(0);
        for row in 0..rows_n {
            pg.text(l, y, 9.0, Font::Regular, MUTED, &format!("Progression {}", row + 1));
            for (i, list) in kba.progressions.iter().enumerate() {
                if let Some(d) = list.get(row) {
                    pg.text(l + 90.0 + i as f64 * cw, y, 10.0, Font::Mono, INK, &d.to_string());
                }
            }
            y += 13.0;
        }
        y += 14.0;
        pg.text(l, y, 10.0, Font::Bold, INK, "Keys");
        y += 6.0;
    }
    let row_h = 14.0;
    let mut zebra = false;
    for n in &sys.nodes {
        if y > 740.0 {
            y = header(&mut doc, &mut page_no) + 6.0;
        }
        let pg = doc.pages.last_mut().expect("page");
        y += row_h;
        if zebra {
            pg.fill_rect(l, y - 10.0, r - l, row_h, ZEBRA);
        }
        zebra = !zebra;
        let indent = f64::from(n.level) * 10.0;
        pg.text(l + 4.0 + indent, y, 9.0, Font::Bold, INK, &n.symbol);
        let mut name = n.name.clone();
        if n.reserved {
            name.push_str(" (reserved)");
        }
        while pdf::text_width(&name, Font::Regular, 9.0) > 300.0 && name.len() > 4 {
            name.pop();
        }
        pg.text(l + 90.0, y, 9.0, Font::Regular, INK, &name);
        pg.text_right(r - 4.0, y, 10.0, Font::Mono, INK, &n.bitting.to_string());
    }
    y += 26.0;
    if y > 700.0 {
        y = header(&mut doc, &mut page_no);
    }
    doc.pages.last_mut().expect("page").text(
        l,
        y,
        10.0,
        Font::Bold,
        INK,
        "Cylinder pinning (B = bottom pin, M = master pins, bottom to top)",
    );
    y += 8.0;
    let col = (r - l - 150.0) / pins as f64;
    let mut zebra = false;
    for row in rows {
        if y > 740.0 {
            y = header(&mut doc, &mut page_no) + 6.0;
        }
        let pg = doc.pages.last_mut().expect("page");
        y += row_h;
        if zebra {
            pg.fill_rect(l, y - 10.0, r - l, row_h, ZEBRA);
        }
        zebra = !zebra;
        let mut label = if row.room.is_empty() || row.door.contains(&row.room) {
            row.door.clone()
        } else {
            format!("{} {}", row.door, row.room)
        };
        while pdf::text_width(&label, Font::Regular, 8.5) > 100.0 && label.len() > 4 {
            label.pop();
        }
        pg.text(l + 4.0, y, 8.5, Font::Regular, INK, &label);
        pg.text(l + 108.0, y, 8.5, Font::Bold, INK, &row.key_symbol);
        for (i, s) in row.stacks.iter().enumerate() {
            pg.text(l + 150.0 + i as f64 * col, y, 8.5, Font::Mono, INK, &stack_text(s));
        }
    }
    if let Some(pg) = doc.pages.last_mut() {
        pg.line(l, 760.0, r, 760.0, 0.5, LINE);
        pg.text(
            l,
            772.0,
            7.0,
            Font::Regular,
            MUTED,
            "Verify every value against the manufacturer's specifications before cutting keys or pinning cores.",
        );
    }
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn exports() {
        let p = sample::demo("2026-12-17T09:00:00Z").unwrap();
        let k = kba(&p).unwrap();
        assert_eq!(k.tmk.len(), 6);
        assert!(k.tier_of_chamber.iter().any(|t| *t > 0));
        let csv = pinning_csv(&p).unwrap();
        assert_eq!(csv.lines().count(), p.doors.len() + 1);
        assert!(csv.lines().nth(1).unwrap().contains('B'));
        let keys = keys_csv(&p).unwrap();
        assert_eq!(keys.lines().count(), p.system.as_ref().unwrap().nodes.len() + 1);
        let pdf = chart_pdf(&p, "2026-12-17T09:00:00Z").unwrap();
        assert!(pdf.starts_with(b"%PDF-1.7"));
    }

    #[test]
    fn csv_injection_is_neutralised() {
        assert_eq!(csv_field("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(csv_field("plain"), "plain");
    }
}
