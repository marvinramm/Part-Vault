//! Part Vault: versions of a design, a list of the workspace's parts, and a label on the model that
//! follows part number and version.
//!
//! A run works on a copy of the open design, and what it changes comes back as one undo step. It
//! cannot save the design's own file (SolidCraft would then refuse the next Save as changed by
//! another program), so a check in writes a version file and leaves the working file to Ctrl+S.

pub mod paths;
pub mod template;
pub mod time;
pub mod vault;

#[cfg(target_arch = "wasm32")]
mod plugin;
