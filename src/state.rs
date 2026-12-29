use memdiff_core::model::{Change, Snapshot};
use memdiff_win::process::Module;

use crate::Row;

#[derive(Default)]
pub struct State {
    pub pid: Option<u32>,
    pub modules: Vec<Module>,
    pub module: String,
    pub a: Option<Snapshot>,
    pub b: Option<Snapshot>,
    pub prep: Vec<Change>,
    pub features: Vec<Row>,
    pub last: Option<usize>,
}

impl State {
    pub fn reset(&mut self) {
        self.a = None;
        self.b = None;
        self.prep.clear();
        self.last = None;
    }
}