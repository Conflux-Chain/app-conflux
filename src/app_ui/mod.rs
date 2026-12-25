pub mod address;
pub mod eip712;
pub mod menu;
pub mod sign;
use ledger_device_sdk::{include_gif, nbgl::NbglGlyph};

#[cfg(any(ledger_device = "stax", ledger_device = "flex"))]
pub const CFX_ICON: NbglGlyph = NbglGlyph::from_include(include_gif!("icons/cfx_64.gif", NBGL));
#[cfg(any(ledger_device = "nanosplus", ledger_device = "nanox"))]
pub const CFX_ICON: NbglGlyph = NbglGlyph::from_include(include_gif!("icons/cfx_14.gif", NBGL));
#[cfg(ledger_device = "apex_p")]
pub const CFX_ICON: NbglGlyph = NbglGlyph::from_include(include_gif!("icons/cfx_48.png", NBGL));
