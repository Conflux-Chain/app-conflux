use alloc::vec::Vec;

use crate::{
    consts::{BIP32_PATH_PREFIX, MAX_BIP32_PATH_LEN},
    AppSW,
};

/// BIP32 path stored as an array of [`u32`].
#[derive(Default)]
pub struct Bip32Path(Vec<u32>);

impl AsRef<[u32]> for Bip32Path {
    fn as_ref(&self) -> &[u32] {
        &self.0
    }
}

impl Bip32Path {
    /// Whether no path has been received yet.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl TryFrom<&[u8]> for Bip32Path {
    type Error = AppSW;

    /// Constructs a [`Bip32Path`] from a given byte array.
    ///
    /// This method will return an error in the following cases:
    /// - the input array is empty,
    /// - the number of bytes in the input array is not a multiple of 4,
    /// - the path has more than [`MAX_BIP32_PATH_LEN`] derivations,
    /// - the path does not start with [`BIP32_PATH_PREFIX`]: the OS terminates an app which
    ///   derives a key outside of the paths it declares.
    ///
    /// # Arguments
    ///
    /// * `data` - Encoded BIP32 path. First byte is the length of the path, as encoded by ragger.
    fn try_from(data: &[u8]) -> Result<Self, Self::Error> {
        // Check data length
        if data.is_empty() // At least the length byte is required
            || (data[0] as usize * 4 != data.len() - 1)
            || data[0] as usize > MAX_BIP32_PATH_LEN
        {
            return Err(AppSW::WrongApduLength);
        }

        let path: Vec<u32> = data[1..]
            .chunks(4)
            .map(|chunk| u32::from_be_bytes(chunk.try_into().unwrap()))
            .collect();

        if !path.starts_with(&BIP32_PATH_PREFIX) {
            return Err(AppSW::KeyDeriveFail);
        }

        Ok(Bip32Path(path))
    }
}
