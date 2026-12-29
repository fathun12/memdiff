use std::fmt;

use iced_x86::{Decoder, DecoderOptions, Instruction, OpKind};

use crate::model::Section;

const LOOKBACK: usize = 64;
const SHORTEST: usize = 8;
const LONGEST: usize = 64;
const INSTRUCTION: usize = 15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aob {
    pub pattern: Vec<Option<u8>>,
    pub offset: u32,
}

impl fmt::Display for Aob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, byte) in self.pattern.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            match byte {
                Some(byte) => write!(f, "{byte:02X}")?,
                None => f.write_str("??")?,
            }
        }
        Ok(())
    }
}

fn boundary(data: &[u8], target: usize) -> usize {
    let mut votes = [0u32; INSTRUCTION];
    for start in target.saturating_sub(LOOKBACK)..=target {
        let mut decoder = Decoder::new(64, &data[start..], DecoderOptions::NONE);
        while decoder.can_decode() {
            let at = start + decoder.position();
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            if at + instruction.len() > target {
                votes[target - at] += 1;
                break;
            }
        }
    }
    (0..INSTRUCTION).rev().max_by_key(|&back| votes[back]).unwrap_or(0)
}

fn mask(bytes: &mut [Option<u8>], decoder: &Decoder, instruction: &Instruction) {
    let offsets = decoder.get_constant_offsets(instruction);
    if offsets.has_displacement() {
        let from = offsets.displacement_offset();
        bytes[from..from + offsets.displacement_size()].fill(None);
    }
    let relative = matches!(
        instruction.op0_kind(),
        OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
    );
    if offsets.has_immediate() && (relative || offsets.immediate_size() == 8) {
        let from = offsets.immediate_offset();
        bytes[from..from + offsets.immediate_size()].fill(None);
    }
}

fn fits(data: &[u8], at: usize, pattern: &[Option<u8>]) -> bool {
    data.get(at..at + pattern.len()).is_some_and(|window| {
        window
            .iter()
            .zip(pattern)
            .all(|(byte, wanted)| wanted.is_none_or(|w| w == *byte))
    })
}

fn search(sections: &[Section], pattern: &[Option<u8>]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        for (at, &byte) in section.data.iter().enumerate() {
            if Some(byte) == pattern[0] && fits(&section.data, at, pattern) {
                found.push((index, at));
            }
        }
    }
    found
}

pub fn build(sections: &[Section], rva: u32) -> Option<Aob> {
    let section = sections
        .iter()
        .find(|s| rva >= s.rva && ((rva - s.rva) as usize) < s.data.len())?;
    let target = (rva - section.rva) as usize;
    let start = target - boundary(&section.data, target);
    let code = &section.data[start..];
    let mut decoder = Decoder::new(64, code, DecoderOptions::NONE);
    let mut pattern = Vec::new();
    let mut found: Option<Vec<(usize, usize)>> = None;

    while decoder.can_decode() {
        let from = decoder.position();
        let instruction = decoder.decode();
        if instruction.is_invalid() || decoder.position() > LONGEST {
            return None;
        }
        pattern.extend(code[from..decoder.position()].iter().map(|&b| Some(b)));
        mask(&mut pattern[from..], &decoder, &instruction);
        if pattern.len() < SHORTEST {
            continue;
        }
        match &mut found {
            Some(list) => list.retain(|&(s, at)| fits(&sections[s].data, at, &pattern)),
            None => found = Some(search(sections, &pattern)),
        }
        if found.as_ref().is_some_and(|list| list.len() == 1) {
            return Some(Aob {
                pattern,
                offset: (target - start) as u32,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections() -> Vec<Section> {
        let mut data = vec![0x90; 128];
        let code = [
            0x48, 0x8B, 0x05, 0x11, 0x22, 0x33, 0x44, 0x89, 0x81, 0xA0, 0x00, 0x00, 0x00, 0xE8,
            0x01, 0x02, 0x03, 0x04,
        ];
        data[32..32 + code.len()].copy_from_slice(&code);
        vec![Section { rva: 0x1000, data }]
    }

    #[test]
    fn masks_and_matches_once() {
        let sections = sections();
        let aob = build(&sections, 0x1027).unwrap();
        assert_eq!(aob.to_string(), "89 81 ?? ?? ?? ?? E8 ?? ?? ?? ??");
        assert_eq!(aob.offset, 0);
        assert_eq!(search(&sections, &aob.pattern).len(), 1);
    }

    #[test]
    fn moves_to_instruction_boundary() {
        let aob = build(&sections(), 0x1029).unwrap();
        assert_eq!(aob.offset, 2);
    }

    #[test]
    fn gives_up_when_not_unique() {
        let sections = [Section { rva: 0, data: vec![0x90; 256] }];
        assert_eq!(build(&sections, 100), None);
    }
}