use crate::{bip32_path::Bip32Path, AppSW};
use alloc::vec::Vec;
use ledger_device_sdk::nbgl::NbglHomeAndSettings;

/// What is being signed. The commands which sign share the same [`Context`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SigningRequest {
    Transaction,
    Cip23Message,
    Eip191Message,
}

// sign context
pub struct Context {
    /// The request being received, from its first chunk until it is signed, denied or fails
    request: Option<SigningRequest>,
    pub raw_tx: Vec<u8>,
    pub path: Bip32Path,
    pub review_finished: bool,
    pub home: NbglHomeAndSettings,
}

// Implement constructor for TxInfo with default values
impl Context {
    // Constructor
    pub fn new() -> Context {
        Context {
            request: None,
            raw_tx: Vec::new(),
            path: Default::default(),
            review_finished: false,
            home: Default::default(),
        }
    }
    // Get review status
    pub fn finished(&self) -> bool {
        self.review_finished
    }
    /// Starts a request with its first chunk, which contains the path. Forgets any former one.
    pub fn start(&mut self, request: SigningRequest, path: &[u8]) -> Result<(), AppSW> {
        self.end_request();
        self.review_finished = false;
        // This will propagate the error if the path is invalid
        self.path = path.try_into()?;
        self.request = Some(request);
        Ok(())
    }
    /// Checks that the received chunk continues the current request.
    pub fn check_continues(&self, request: SigningRequest) -> Result<(), AppSW> {
        if self.request == Some(request) {
            Ok(())
        } else {
            Err(AppSW::BadState)
        }
    }
    /// Forgets the request, so that it cannot be continued, and gives its memory back. The
    /// review status is kept, to show the result of the review.
    pub fn end_request(&mut self) {
        self.request = None;
        self.raw_tx = Vec::new();
        self.path = Default::default();
    }
}
