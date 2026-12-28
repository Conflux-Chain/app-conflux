/*****************************************************************************
 *   Ledger App Conflux Rust.
 *   (c) 2023 Conflux Foundation.
 *
 *  Licensed under the Apache License, Version 2.0 (the "License");
 *  you may not use this file except in compliance with the License.
 *  You may obtain a copy of the License at
 *
 *      http://www.apache.org/licenses/LICENSE-2.0
 *
 *  Unless required by applicable law or agreed to in writing, software
 *  distributed under the License is distributed on an "AS IS" BASIS,
 *  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 *  See the License for the specific language governing permissions and
 *  limitations under the License.
 *****************************************************************************/
use crate::{
    app_ui::sign::ui_display_tx,
    consts::MAX_TRANSACTION_LEN,
    handlers::{
        common::{Context, SigningRequest},
        hash_sign_and_send,
    },
    types::Transaction,
    AppSW,
};
use alloy_rlp::Decodable;
use ledger_device_sdk::io::Comm;

pub fn handler_sign_tx(
    comm: &mut Comm,
    chunk: u8,
    more: bool,
    ctx: &mut Context,
) -> Result<(), AppSW> {
    // Try to get data from comm
    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    // First chunk, try to parse the path
    if chunk == 0 {
        return ctx.start(SigningRequest::Transaction, data);
    }

    // Next chunks, append data to raw_tx and return or parse
    // the transaction if it is the last chunk.
    let result = handle_tx_chunk(comm, more, ctx);
    if !more || result.is_err() {
        ctx.end_request();
    }
    result
}

fn handle_tx_chunk(comm: &mut Comm, more: bool, ctx: &mut Context) -> Result<(), AppSW> {
    ctx.check_continues(SigningRequest::Transaction)?;

    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    if ctx.raw_tx.len() + data.len() > MAX_TRANSACTION_LEN {
        return Err(AppSW::TxWrongLength);
    }

    // Append data to raw_tx
    ctx.raw_tx.extend(data);

    // If we expect more chunks, return
    if more {
        return Ok(());
    }

    // Otherwise, try to deserialize the transaction
    let tx = Transaction::decode(&mut ctx.raw_tx.as_slice()).map_err(|_| AppSW::TxParsingFail)?;
    // Display transaction. If user approves
    // the transaction, sign it. Otherwise,
    // return a "deny" status word.
    ctx.review_finished = true;
    if ui_display_tx(&tx, ctx)? {
        hash_sign_and_send(comm, &ctx.path, &ctx.raw_tx)
    } else {
        Err(AppSW::Deny)
    }
}
