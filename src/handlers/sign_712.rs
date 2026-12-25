use crate::{
    app_ui::eip712::ui_display_712_message,
    bip32_path::Bip32Path,
    eip712::{
        types::{Eip712FieldDefinition, Eip712FieldValue},
        utils::{ensure_heap, parse_utf8_string},
        Eip712Context, CIP23_DOMAIN_TYPE_NAME, EIP712_DOMAIN_TYPE_NAME,
    },
    handlers::sign_and_send,
    ins_consts::p2_eip712_struct_impl,
    AppSW,
};
use alloc::borrow::ToOwned;
use ledger_device_sdk::io::Comm;

/// Memory kept free when storing a part of the message. More than what is allocated for the
/// content of one APDU.
const APDU_HEAP_MARGIN: usize = 1024;

pub fn handler_sign_712_struct_definition(
    comm: &mut Comm,
    is_struct_name: bool,
    ctx: &mut Eip712Context,
) -> Result<(), AppSW> {
    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    ensure_heap(APDU_HEAP_MARGIN).map_err(|_| AppSW::TxWrongLength)?;

    if is_struct_name {
        if ctx.current_struct_name.is_none() {
            ctx.reset();
        } else {
            ctx.complete_one_struct_def();
        }
        // decode struct name
        let struct_name = parse_utf8_string(data).map_err(|_| AppSW::InvalidData)?;
        ctx.current_struct_name = Some(struct_name);
    } else {
        // decode struct info
        if ctx.current_struct_name.is_none() {
            return Err(AppSW::InvalidData); // We need a struct name before we can add fields
        }

        let field_definition =
            Eip712FieldDefinition::from_bytes(data).map_err(|_| AppSW::InvalidData)?;
        ctx.current_struct_fields
            .try_reserve(1)
            .map_err(|_| AppSW::TxWrongLength)?;
        ctx.current_struct_fields.push(field_definition);
    }

    Ok(())
}

// must first pass EIP712Domain implementation, and then primary type's implementation
pub fn handler_sign_712_struct_impl(
    comm: &mut Comm,
    more: bool,
    data_type: u8,
    ctx: &mut Eip712Context,
) -> Result<(), AppSW> {
    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    ensure_heap(APDU_HEAP_MARGIN).map_err(|_| AppSW::TxWrongLength)?;
    ctx.current_struct_field_values
        .try_reserve(1)
        .map_err(|_| AppSW::TxWrongLength)?;

    match data_type {
        p2_eip712_struct_impl::ROOT_STRUCT => {
            ctx.complete_one_struct_def();

            let struct_name = parse_utf8_string(data).map_err(|_| AppSW::InvalidString)?;

            // EIP712_DOMAIN_TYPE_NAME must come first
            let is_domain_type = struct_name.as_str() == CIP23_DOMAIN_TYPE_NAME
                || struct_name.as_str() == EIP712_DOMAIN_TYPE_NAME;
            if ctx.current_root_struct.is_none() && !is_domain_type {
                return Err(AppSW::InvalidData);
            }
            ctx.parse_eip712_domain().map_err(|_| AppSW::InvalidData)?;

            ctx.current_root_struct = Some(struct_name);
        }
        p2_eip712_struct_impl::ARRAY => {
            if data.len() != 1 {
                return Err(AppSW::WrongDataLength);
            }
            ctx.current_struct_field_values.push(Eip712FieldValue {
                value: data.to_owned(),
                is_array_size: true,
            });
        }
        p2_eip712_struct_impl::STRUCT_FIELD => {
            ctx.field_data
                .try_reserve(data.len())
                .map_err(|_| AppSW::TxWrongLength)?;

            if ctx.rest_len_to_read == 0 {
                if data.len() < 2 {
                    return Err(AppSW::WrongDataLength);
                }
                let len_bytes = [data[0], data[1]];
                let total_size = u16::from_be_bytes(len_bytes) as usize;
                let curr_data_size = data.len() - 2;
                let size_to_copy = if total_size > curr_data_size {
                    curr_data_size
                } else {
                    total_size
                };
                let field_value = &data[2..2 + size_to_copy];
                ctx.field_data.extend_from_slice(field_value);
                if size_to_copy < total_size {
                    ctx.rest_len_to_read = total_size - size_to_copy;
                }
            } else {
                let curr_data_size = data.len();
                if ctx.rest_len_to_read < curr_data_size {
                    return Err(AppSW::WrongDataLength);
                }
                ctx.field_data.extend_from_slice(data);
                ctx.rest_len_to_read -= curr_data_size;
            }

            if !more {
                // The value must have been received entirely
                if ctx.rest_len_to_read != 0 {
                    return Err(AppSW::WrongDataLength);
                }
                let mut field_data = core::mem::take(&mut ctx.field_data);
                field_data.shrink_to_fit();
                ctx.current_struct_field_values
                    .push(Eip712FieldValue::from_bytes(field_data));
            }
        }
        _ => {
            // should not happen
            return Err(AppSW::InternalError);
        }
    }
    Ok(())
}

pub fn handler_sign_712(comm: &mut Comm, ctx: &mut Eip712Context) -> Result<(), AppSW> {
    // Retrieve the BIP32 path first: an invalid one must not be found after the review
    let data = comm.get_data().map_err(|_| AppSW::WrongApduLength)?;
    let path: Bip32Path = data.try_into()?;

    let message_reviewed = ui_display_712_message(ctx)?;
    if !message_reviewed {
        ctx.reset();
        return Err(AppSW::Deny);
    }

    // compute 712 message hash
    let message_hash = ctx.custom_eip712_signing_hash();
    let message_hash = match message_hash {
        Ok(h) => h,
        Err(err_msg) => {
            comm.append(err_msg.as_bytes());
            return Err(AppSW::Deny);
        }
    };

    // reset the context
    ctx.reset();

    // sign
    sign_and_send(comm, &path, message_hash.as_slice())?;

    Ok(())
}
