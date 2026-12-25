use crate::{
    app_ui::sign::ui_display_personal_message,
    handlers::{common::Context, hash_parts_sign_and_send},
    AppSW,
};
use alloc::{format, vec::Vec};
use ledger_device_sdk::io::Comm;

pub fn handler_personal_sign(
    comm: &mut Comm,
    chunk: u8,
    more: bool,
    ctx: &mut Context,
    eip191: bool,
) -> Result<(), AppSW> {
    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    // First chunk, try to parse the path
    if chunk == 0 {
        // Reset transaction context
        ctx.reset();
        // This will propagate the error if the path is invalid
        ctx.path = data.try_into()?;
        Ok(())
    // Next chunks, append data to raw_tx and return or parse
    // the transaction if it is the last chunk.
    } else {
        // The path must have been received first
        if ctx.path.is_empty() {
            return Err(AppSW::BadState);
        }

        // Append data to raw_tx. The message has no fixed maximum length: refuse it when it
        // does not fit in memory, since a failed allocation would exit the app.
        if ctx.raw_tx.try_reserve_exact(data.len()).is_err() {
            ctx.reset();
            return Err(AppSW::TxWrongLength);
        }
        ctx.raw_tx.extend_from_slice(data);

        // If we expect more chunks, return
        if more {
            ctx.review_finished = false;
            Ok(())
        // Otherwise, review and sign the message
        } else {
            let result = review_and_sign(comm, ctx, eip191);
            // Give the memory of the message back
            ctx.raw_tx = Vec::new();
            result
        }
    }
}

fn review_and_sign(comm: &mut Comm, ctx: &mut Context, eip191: bool) -> Result<(), AppSW> {
    // Display message. If user approves the message, sign it. Otherwise, return a "deny"
    // status word.
    let approved = ui_display_personal_message(ctx)?;
    ctx.review_finished = true;
    if !approved {
        return Err(AppSW::Deny);
    }

    let chain_name = if eip191 { "Ethereum" } else { "Conflux" };
    let prefix = format!("\x19{} Signed Message:\n{}", chain_name, ctx.raw_tx.len());
    hash_parts_sign_and_send(comm, &ctx.path, &[prefix.as_bytes(), &ctx.raw_tx])
}
