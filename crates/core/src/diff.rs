use std::ops::Range;

use crate::model::{Change, DiffError, Kind, Snapshot};

pub const MERGE_GAP: usize = 8;

pub fn diff(before: &Snapshot, after: &Snapshot) -> Result<Vec<Change>, DiffError> {
    if before.pid != after.pid || before.base != after.base || before.module != after.module {
        return Err(DiffError::DifferentSession);
    }
    if before.sections.len() != after.sections.len() {
        return Err(DiffError::DifferentLayout);
    }

    let mut changes = Vec::new();
    for (old, new) in before.sections.iter().zip(&after.sections) {
        if old.rva != new.rva || old.data.len() != new.data.len() {
            return Err(DiffError::DifferentLayout);
        }
        for range in ranges(&old.data, &new.data) {
            changes.push(Change {
                rva: old.rva + range.start as u32,
                before: old.data[range.clone()].to_vec(),
                after: new.data[range.clone()].to_vec(),
                kind: classify(&new.data[range.start..], range.len()),
            });
        }
    }
    Ok(changes)
}

pub fn overlaps(change: &Change, others: &[Change]) -> bool {
    let end = |c: &Change| c.rva as usize + c.after.len();
    others
        .iter()
        .any(|o| (change.rva as usize) < end(o) && (o.rva as usize) < end(change))
}

fn ranges(old: &[u8], new: &[u8]) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for (i, _) in old.iter().zip(new).enumerate().filter(|(_, (a, b))| a != b) {
        match found.last_mut() {
            Some(last) if i - last.end <= MERGE_GAP => last.end = i + 1,
            _ => found.push(i..i + 1),
        }
    }
    found
}

fn classify(tail: &[u8], len: usize) -> Kind {
    match tail {
        _ if tail[..len].iter().all(|&b| b == 0x90) => Kind::Nop,
        [0xE9, ..] => Kind::JumpRel,
        [0xFF, 0x25, ..] => Kind::JumpIndirect,
        _ => Kind::Patch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Section;

    fn snapshot(data: Vec<u8>) -> Snapshot {
        Snapshot {
            pid: 1,
            base: 0x1000,
            module: "game.exe".into(),
            sections: vec![Section { rva: 0x1000, data }],
        }
    }

    #[test]
    fn identical_has_no_changes() {
        let a = snapshot(vec![0; 64]);
        assert_eq!(diff(&a, &a), Ok(Vec::new()));
    }

    #[test]
    fn detects_nop_and_jump() {
        let a = snapshot(vec![0; 64]);
        let mut b = a.clone();
        b.sections[0].data[4..7].fill(0x90);
        b.sections[0].data[40] = 0xE9;
        let changes = diff(&a, &b).unwrap();
        assert_eq!(changes.len(), 2);
        assert_eq!((changes[0].rva, changes[0].kind), (0x1004, Kind::Nop));
        assert_eq!((changes[1].rva, changes[1].kind), (0x1028, Kind::JumpRel));
    }

    #[test]
    fn merges_only_within_gap() {
        let a = snapshot(vec![0; 64]);
        let mut b = a.clone();
        for i in [0, 9, 19] {
            b.sections[0].data[i] = 1;
        }
        let changes = diff(&a, &b).unwrap();
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].after.len(), 10);
    }

    #[test]
    fn rejects_other_session() {
        let a = snapshot(vec![0; 8]);
        let mut b = a.clone();
        b.pid = 2;
        assert_eq!(diff(&a, &b), Err(DiffError::DifferentSession));
    }
}