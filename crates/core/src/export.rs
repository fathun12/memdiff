use serde::Serialize;

use crate::model::Kind;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub feature: String,
    pub module: String,
    pub rva: u32,
    pub kind: Kind,
    pub before: String,
    pub after: String,
    pub aob: Option<String>,
    pub aob_offset: u32,
    pub hook_target: Option<String>,
    pub hook_code: Option<String>,
    pub touches_setup: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    setup: &'a [Entry],
    features: &'a [Entry],
}

pub fn hex(bytes: &[u8]) -> String {
    let text: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    text.join(" ")
}

pub fn json(setup: &[Entry], features: &[Entry]) -> String {
    serde_json::to_string_pretty(&Report { setup, features }).unwrap_or_default()
}

pub fn markdown(setup: &[Entry], features: &[Entry]) -> String {
    let mut text = String::from("# MemDiff\n");
    for (title, list) in [("setup", setup), ("features", features)] {
        text.push_str(&format!("\n## {title}\n"));
        for e in list {
            text.push_str(&format!("\n### {}+{:X} {}\n\n", e.module, e.rva, e.feature));
            text.push_str(&format!("- kind: {:?}\n", e.kind));
            text.push_str(&format!("- before: `{}`\n", e.before));
            text.push_str(&format!("- after: `{}`\n", e.after));
            if let Some(aob) = &e.aob {
                text.push_str(&format!("- aob (+{}): `{aob}`\n", e.aob_offset));
            }
            if let Some(target) = &e.hook_target {
                text.push_str(&format!("- hook target: `{target}`\n"));
            }
            if let Some(code) = &e.hook_code {
                text.push_str(&format!("- hook code: `{code}`\n"));
            }
            if e.touches_setup {
                text.push_str("- touches setup: yes\n");
            }
        }
    }
    text
}