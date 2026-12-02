//! The background purr: the purr channel of the ambience mixer, so it plays with the
//! window closed, on Windows and on a Mac alike, and mixes with rain or a fire.

/// Is it purring?
pub fn is_on() -> bool {
    crate::ambience::is_on("purr")
}

/// Start or stop purring (and set the level). Returns whether it purrs now.
pub fn set(on: bool, volume: Option<u32>) -> bool {
    crate::ambience::set("purr", Some(on), volume);
    is_on()
}
