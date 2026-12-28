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
    app_ui::{check_fields, CFX_ICON},
    cfx_addr::{cfx_addr_encode, Network},
    handlers::common::Context,
    settings::Settings,
    types::{cfx_str, Transaction, U256},
    AppSW,
};

use alloc::{format, vec};
use alloy_primitives::hex;
use ledger_device_sdk::nbgl::{Field, NbglChoice, NbglReview, PageIndex};

/// Displays a transaction and returns true if user approved it.
///
/// This method can return [`AppSW::TxDisplayFail`] error
///
/// # Arguments
///
/// * `tx` - Transaction to be displayed for validation
pub fn ui_display_tx(tx: &Transaction, ctx: &mut Context) -> Result<bool, AppSW> {
    let fully_decoded = tx.fully_decoded();

    let value_str = cfx_str(&tx.value).ok_or(AppSW::TxDisplayFail)?;
    let value_with_unit = format!("{} CFX", value_str);

    let network = Network::from_network_id(tx.chain_id);
    let to_str = cfx_addr_encode(tx.to.as_slice(), network).map_err(|_e| AppSW::AddrDisplayFail)?;

    // Refuse to sign when the fee overflows: it cannot be displayed truthfully
    let max_gas_fee = tx.max_gas_fee().ok_or(AppSW::TxDisplayFail)?;
    let fee_str = cfx_str(&max_gas_fee).ok_or(AppSW::TxDisplayFail)?;
    let fee_with_unit = format!("{} CFX", fee_str);

    // Define transaction review fields
    let mut my_fields = vec![
        Field {
            name: "Amount",
            value: value_with_unit.as_str(),
        },
        Field {
            name: "To",
            value: to_str.as_str(),
        },
        Field {
            name: "Max Gas Fees",
            value: fee_with_unit.as_str(),
        },
    ];

    // If max storage fee is not zero, add it to the review fields
    let storage_fee_str = cfx_str(&tx.max_storage_fee()).ok_or(AppSW::TxDisplayFail)?;
    let storage_fee_with_unit = format!("{} CFX", storage_fee_str);
    if tx.max_storage_fee() > U256::ZERO {
        my_fields.push(Field {
            name: "Max Storage Fees",
            value: storage_fee_with_unit.as_str(),
        });
    }

    // If data is not empty, add it to the review fields
    let data_str = format!("0x{}", hex::encode(tx.data.clone()).to_uppercase());
    if !tx.data.is_empty() {
        my_fields.push(Field {
            name: "Data",
            value: data_str.as_str(),
        });
    }

    let settings: Settings = Default::default();

    if !fully_decoded && settings.get_element(0)? == 0 {
        let confirmed = NbglChoice::new().show(
            "This transaction cannot be clear-signed",
            "Enable blind signing in the settings to sign this transaction.",
            "Go to settings",
            "Reject transaction",
        );

        if confirmed {
            ctx.home.set_start_page(PageIndex::Settings(0));
        }

        return Ok(false);
    } else {
        ctx.home.set_start_page(PageIndex::Home);
    }

    // Create NBGL review. Maximum number of fields and string buffer length can be customised
    // with constant generic parameters of NbglReview. Default values are 32 and 1024 respectively.
    let mut review: NbglReview = NbglReview::new()
        .titles(
            "Review transaction\nto send CFX",
            "",
            "Sign transaction\nto send CFX",
        )
        .glyph(&CFX_ICON);

    if !fully_decoded {
        review = review.blind();
    }

    // If second setting switch is disabled do not display the transaction data
    if settings.get_element(1)? == 0 && !tx.data.is_empty() {
        let field_len = my_fields.len() - 1;
        Ok(review.show(&my_fields[0..field_len]))
    } else {
        Ok(review.show(&my_fields))
    }
}

pub fn ui_display_personal_message(ctx: &Context) -> Result<bool, AppSW> {
    let msg = core::str::from_utf8(&ctx.raw_tx).map_err(|_| AppSW::TxDisplayFail)?;

    // Not a `vec!`: the message may have left no memory for it
    let my_fields = [Field {
        name: "Message",
        value: msg,
    }];
    check_fields(&my_fields)?;

    let review: NbglReview = NbglReview::new()
        .titles(
            "Review message",
            "This is a personal message",
            "Sign message",
        )
        .glyph(&CFX_ICON);

    Ok(review.show(&my_fields))
}
