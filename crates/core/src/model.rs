#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub rva: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub pid: u32,
    pub base: u64,
    pub module: String,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Kind {
    Nop,
    JumpRel,
    JumpIndirect,
    Patch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub rva: u32,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffError {
    DifferentSession,
    DifferentLayout,
}