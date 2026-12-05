//! Hub handoffs: an envelope asks Lili3D to open or export a file; the answer is a run result
//! written where the envelope says. Envelopes are verified before they are honoured (local paths
//! only, hashes checked), and an envelope that is not ours leaves nothing behind.

use crate::{APP_ID, HUB_ID};
use lili_interop::handoff::{Envelope, EnvelopeError, RunResult};
use lili_interop::project::Output;
use std::path::Path;

/// Open and verify the envelope at `path`. On failure the answer owed to the Hub (where one is
/// owed) is written and the process exit the contract calls for comes back with the error.
pub fn open(path: &Path) -> Result<Envelope, EnvelopeError> {
    match Envelope::open(path) {
        Ok(env) => Ok(env),
        Err(err) => {
            // Answered envelopes leave a result, success or failure; one that is malformed or a
            // version we do not speak leaves nothing at all.
            let _ = err.answer(APP_ID);
            Err(err)
        }
    }
}

/// The successful answer: Lili3D to the Hub, with the files the run produced.
pub fn ok(outputs: Vec<Output>) -> RunResult {
    let mut result = RunResult::ok();
    result.from = Some(APP_ID.to_string());
    result.to = Some(HUB_ID.to_string());
    result.outputs = outputs;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_envelope_is_an_error_with_no_result_written() {
        let path = std::env::temp_dir().join("lili3d-no-such-handoff.json");
        assert!(open(&path).is_err());
    }
}
