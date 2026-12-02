//! What a node is given of its makes' demand by its command: the marks
//! of each `--via` machine, the budget file and the taints file.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crate::link::dial::Program;
use crate::made::Via;

/// Each `--via` machine's name, as its dial learns it once linked, with
/// what its `--via-marks` said of it.
pub type ViaMarks = Vec<(Arc<OnceLock<String>>, Via)>;

/// What a node is given of its makes' demand: each `--via` machine's
/// marks, by the name its dial learns, and the budget file, if any.
#[derive(Default)]
pub struct Given {
    /// Each `--via` machine's name, as its dial learns it, and its marks.
    pub via_marks: ViaMarks,
    /// The file `--makes-within` names.
    pub makes_within: Option<PathBuf>,
    /// The file `--vias-taints` names.
    pub taints: Option<PathBuf>,
    /// The accounts besides root and the node's own trusted to own a
    /// folder above the taints file: none, as the node's command gives
    /// it. A test adds the one a build's sandbox shows root as, 65534,
    /// as the declarers its runs trust do.
    pub taint_owners: Vec<u32>,
}

/// Each `--via-marks` given, by the name its `--via` machine's dial learns
/// as it links, so the marks follow the machine rather than its place.
///
/// # Errors
///
/// When one names a place no `--via` of `programs` dials, as a mistyped
/// place would leave the machine it meant unmarked.
pub fn via_marks(programs: &[Program], marks: Vec<(String, Via)>) -> Result<ViaMarks, String> {
    marks
        .into_iter()
        .map(|(place, marks)| {
            let program = programs
                .iter()
                .find(|program| program.place == place)
                .ok_or_else(|| format!("--via-marks names {place}, but no --via dials it"))?;
            Ok((program.named.clone(), marks))
        })
        .collect()
}
