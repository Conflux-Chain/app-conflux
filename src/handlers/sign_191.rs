use crate::{
    app_ui::sign::ui_display_personal_message,
    handlers::{
        common::{Context, SigningRequest},
        hash_parts_sign_and_send,
    },
    AppSW,
};
use alloc::format;
use ledger_device_sdk::io::Comm;

pub fn handler_personal_sign(
    comm: &mut Comm,
    chunk: u8,
    more: bool,
    ctx: &mut Context,
    eip191: bool,
) -> Result<(), AppSW> {
    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    let request = if eip191 {
        SigningRequest::Eip191Message
    } else {
        SigningRequest::Cip23Message
    };
    // First chunk, try to parse the path
    if chunk == 0 {
        return ctx.start(request, data);
    }

    // Next chunks, append data to raw_tx, then review and
    // sign the message if it is the last chunk.
    let result = handle_message_chunk(comm, more, ctx, request);
    if !more || result.is_err() {
        ctx.end_request();
    }
    result
}

fn handle_message_chunk(
    comm: &mut Comm,
    more: bool,
    ctx: &mut Context,
    request: SigningRequest,
) -> Result<(), AppSW> {
    ctx.check_continues(request)?;

    // The message has no fixed maximum length: refuse it when it does not fit in memory, since
    // a failed allocation would exit the app.
    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    ctx.raw_tx
        .try_reserve_exact(data.len())
        .map_err(|_| AppSW::TxWrongLength)?;
    ctx.raw_tx.extend_from_slice(data);

    // If we expect more chunks, return
    if more {
        Ok(())
    } else {
        review_and_sign(comm, ctx, request)
    }
}

fn review_and_sign(
    comm: &mut Comm,
    ctx: &mut Context,
    request: SigningRequest,
) -> Result<(), AppSW> {
    // Display message. If user approves the message, sign it. Otherwise, return a "deny"
    // status word.
    let approved = ui_display_personal_message(ctx)?;
    ctx.review_finished = true;
    if !approved {
        return Err(AppSW::Deny);
    }

    let chain_name = match request {
        SigningRequest::Eip191Message => "Ethereum",
        _ => "Conflux",
    };
    let prefix = format!("\x19{} Signed Message:\n{}", chain_name, ctx.raw_tx.len());
    hash_parts_sign_and_send(comm, &ctx.path, &[prefix.as_bytes(), &ctx.raw_tx])
}
