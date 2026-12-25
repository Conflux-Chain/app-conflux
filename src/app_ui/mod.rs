pub mod address;
pub mod eip712;
pub mod menu;
pub mod sign;
pub mod text;

use crate::AppSW;
use alloc::vec::Vec;
use ledger_device_sdk::{
    include_gif,
    nbgl::{Field, NbglGlyph, TagValue},
};
use text::is_displayable;

#[cfg(any(ledger_device = "stax", ledger_device = "flex"))]
pub const CFX_ICON: NbglGlyph = NbglGlyph::from_include(include_gif!("icons/cfx_64.gif", NBGL));
#[cfg(any(ledger_device = "nanosplus", ledger_device = "nanox"))]
pub const CFX_ICON: NbglGlyph = NbglGlyph::from_include(include_gif!("icons/cfx_14.gif", NBGL));
#[cfg(ledger_device = "apex_p")]
pub const CFX_ICON: NbglGlyph = NbglGlyph::from_include(include_gif!("icons/cfx_48.png", NBGL));

/// Checks that the SDK can show `fields` holding data chosen by the host.
///
/// Their characters must be displayable, see [`text::escape_text`].
///
/// The SDK copies the fields to C strings and exits the app if there is not enough memory. This makes the same allocations beforehand, in a
/// way that can fail, then frees them.
pub fn check_fields(fields: &[Field]) -> Result<(), AppSW> {
    /// Sizes per field of the lists that the SDK allocates besides the `TagValue`s and the
    /// strings. `strings`, larger than its counterpart in the SDK, stands for the rest.
    const LISTS_BYTES_PER_FIELD: [usize; 2] = [8, 16];
    /// What the SDK allocates once: the titles of the review
    const TITLES_BYTES: usize = 128;

    if fields
        .iter()
        .any(|f| !f.name.chars().chain(f.value.chars()).all(is_displayable))
    {
        return Err(AppSW::TxDisplayFail);
    }

    let reserve = |bytes: usize| -> Result<Vec<u8>, AppSW> {
        let mut block = Vec::new();
        block
            .try_reserve_exact(bytes)
            .map_err(|_| AppSW::TxWrongLength)?;
        // Keep the compiler from removing the unused allocation
        core::hint::black_box(block.as_ptr());
        Ok(block)
    };

    let _titles = reserve(TITLES_BYTES)?;
    let _tag_values = reserve(fields.len() * size_of::<TagValue>())?;
    let mut strings: Vec<Vec<u8>> = Vec::new();
    strings
        .try_reserve_exact(fields.len() * 2)
        .map_err(|_| AppSW::TxWrongLength)?;
    for field in fields {
        strings.push(reserve(field.name.len() + 1)?);
        strings.push(reserve(field.value.len() + 1)?);
    }
    let _lists = [
        reserve(fields.len() * LISTS_BYTES_PER_FIELD[0])?,
        reserve(fields.len() * LISTS_BYTES_PER_FIELD[1])?,
    ];
    Ok(())
}
