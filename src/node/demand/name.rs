//! What a machine's name may be where a take's word names a room or
//! a reading's sentence draws a name, the two that ask it, so
//! nothing else that might stand there is ever taken or said. No
//! reader of a file asks it.

/// The most bytes a machine's name holds.
pub const MOST_NAME_BYTES: usize = 64;

/// Whether `name` could be a machine's: letters, digits, dashes, dots
/// and underscores, up to [`MOST_NAME_BYTES`] of them.
#[must_use]
pub fn names_a_machine(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MOST_NAME_BYTES
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}
