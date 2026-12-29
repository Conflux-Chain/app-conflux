use crate::{
    app_ui::{check_fields, ensure_blind_signing_enabled, text::escape_text, CFX_ICON},
    eip712::{Eip712Context, CIP23_DOMAIN_TYPE_NAME, EIP712_DOMAIN_TYPE_NAME},
    AppSW,
};
use alloc::{borrow::Cow, format, vec::Vec};
use ledger_device_sdk::nbgl::{Field, NbglHomeAndSettings, NbglReview, PageIndex, TransactionType};
use ledger_rust_eip712::{parser, utils::ensure_heap};

pub fn ui_display_712_message(
    ctx: &Eip712Context,
    home: &mut NbglHomeAndSettings,
) -> Result<bool, AppSW> {
    // Nothing to sign if the message was not received
    let primary_type = ctx.current_root_struct.as_ref().ok_or(AppSW::BadState)?;

    let base_count = 2; // two "Review struct"
    let domain_count = ctx.eip712_domain.name.is_some() as usize
        + ctx.eip712_domain.version.is_some() as usize
        + ctx.eip712_domain.chain_id.is_some() as usize
        + ctx.eip712_domain.verifying_contract.is_some() as usize
        + ctx.eip712_domain.salt.is_some() as usize;
    let field_count = ctx.current_struct_field_values.len();
    let max_fields = base_count + domain_count + field_count;
    ensure_heap(max_fields * size_of::<Field>()).map_err(|_| AppSW::TxWrongLength)?;
    let mut my_fields: Vec<Field> = Vec::with_capacity(max_fields);

    let domain_type_name = if ctx.is_cip23_domain() {
        CIP23_DOMAIN_TYPE_NAME
    } else {
        EIP712_DOMAIN_TYPE_NAME
    };

    my_fields.push(Field {
        name: "Review struct",
        value: domain_type_name,
    });

    let name = ctx.eip712_domain.name.as_deref().map(escape_text);
    let name = name.transpose()?;
    if let Some(s) = name.as_ref() {
        my_fields.push(Field {
            name: "Name",
            value: s,
        });
    }

    let version = ctx.eip712_domain.version.as_deref().map(escape_text);
    let version = version.transpose()?;
    if let Some(s) = version.as_ref() {
        my_fields.push(Field {
            name: "Version",
            value: s,
        });
    }

    let chain_id_str = ctx
        .eip712_domain
        .chain_id
        .as_ref()
        .map(|c| format!("{}", c));
    if let Some(s) = chain_id_str.as_ref() {
        my_fields.push(Field {
            name: "ChainId",
            value: s.as_str(),
        });
    }

    let contract_addr_str = ctx
        .eip712_domain
        .verifying_contract
        .as_ref()
        .map(|c| format!("{}", c));
    if let Some(s) = contract_addr_str.as_ref() {
        my_fields.push(Field {
            name: "Verifying Contract",
            value: s.as_str(),
        });
    }

    let salt_str = ctx.eip712_domain.salt.as_ref().map(|s| format!("{}", s));
    if let Some(s) = salt_str.as_ref() {
        my_fields.push(Field {
            name: "Salt",
            value: s.as_str(),
        });
    }

    my_fields.push(Field {
        name: "Review struct",
        value: primary_type,
    });

    let type_schema = parser::build_schema(&ctx.struct_definitions, primary_type)
        .map_err(|_| AppSW::TxDisplayFail)?;

    let mut data_iter = ctx
        .current_struct_field_values
        .iter()
        .map(|v| v.value.as_slice());

    let mut fields = parser::build_ui_fields(&type_schema, &mut data_iter, "")
        .map_err(|_| AppSW::TxDisplayFail)?;
    for field in &mut fields {
        if let Cow::Owned(escaped) = escape_text(&field.value)? {
            field.value = Cow::Owned(escaped);
        }
    }

    // Does not allocate: there is at most one displayed field per received value
    my_fields.extend(fields.iter().map(|f| Field {
        name: f.name,
        value: f.value.as_ref(),
    }));
    check_fields(&my_fields)?;

    if !ensure_blind_signing_enabled(home, "message")? {
        return Ok(false);
    }
    home.set_start_page(PageIndex::Home);

    let review: NbglReview = NbglReview::new()
        .titles(
            "Review Typed Message",
            "Blind signing required",
            "Accept risk and sign message",
        )
        .tx_type(TransactionType::Message)
        .blind()
        .glyph(&CFX_ICON);

    Ok(review.show(&my_fields))
}
