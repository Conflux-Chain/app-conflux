use crate::AppSW;
use ledger_device_sdk::nvm::*;

const SETTINGS_SIZE: usize = 10;
// `nvm_data!` is necessary to store the object in NVM and not in RAM
ledger_device_sdk::nvm_data! {
    static mut DATA: AtomicStorage<[u8; SETTINGS_SIZE]> =
        AtomicStorage::new(&[0u8; SETTINGS_SIZE]);
}

#[derive(Clone, Copy)]
pub struct Settings;

impl Default for Settings {
    fn default() -> Self {
        Settings
    }
}

impl Settings {
    /// Returns mutable access to the raw persisted settings storage, for `nvm_settings`.
    ///
    /// # Safety
    /// No other reference to the storage may be in use while the returned one is: call it
    /// once, when the settings screen is built, and do not read the storage through another
    /// reference while that screen is shown.
    #[inline(never)]
    #[allow(unused)]
    pub unsafe fn get_mut(&mut self) -> &'static mut AtomicStorage<[u8; SETTINGS_SIZE]> {
        let data = &raw mut DATA;
        // SAFETY: the pointer to the static is valid and aligned, and the caller guarantees
        // that no other reference to the storage is in use while the returned one is.
        unsafe { (*data).get_mut() }
    }

    #[inline(never)]
    #[allow(unused)]
    pub fn get_ref(&mut self) -> &AtomicStorage<[u8; SETTINGS_SIZE]> {
        let data = &raw const DATA;
        unsafe { (*data).get_ref() }
    }

    #[allow(unused)]
    pub fn get_element(&self, index: usize) -> Result<u8, AppSW> {
        if index >= SETTINGS_SIZE {
            return Err(AppSW::InternalError);
        }
        let data = &raw const DATA;
        let storage = unsafe { (*data).get_ref() };
        let settings = storage.get_ref();
        Ok(settings[index])
    }

    #[allow(unused)]
    // can be used to set a value in the settings
    pub fn set_element(&self, index: usize, value: u8) -> Result<(), AppSW> {
        if index >= SETTINGS_SIZE {
            return Err(AppSW::InternalError);
        }
        let data = &raw mut DATA;
        let storage = unsafe { (*data).get_mut() };
        let mut updated_data = *storage.get_ref();
        updated_data[index] = value;
        storage.update(&updated_data);
        Ok(())
    }
}
