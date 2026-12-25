"""What is signed must be shown to the user, or refused."""
import pytest
import rlp
from cfx_address import Base32Address
from ragger.error import ExceptionRAPDU

from application_client.command_sender import CLA, P1, P2, ConfluxCommandSender, Errors, InsType
from application_client.response_unpacker import unpack_get_public_key_response, unpack_vrs_response
from application_client.transaction import Transaction
from test_malformed_input import (DOMAIN, PATH as PACKED_PATH, STRING, define, field, implement)
from utils import (SETTING_BLIND_SIGNING, check_rs_cfx_prefix_msg_signature_validity,
                   check_rs_prefix_msg_signature_validity, check_rs_signature_validity,
                   enable_setting, refuse_blind_signing)

PATH = "m/44'/503'/0'/0/0"
USER_ADDRESS = "0x1123456789012345678901234567890123456789"
CONTRACT_ADDRESS = "0x8123456789012345678901234567890123456789"
MAIN_NET_ID = 1029


def build_tx(**kwargs) -> bytes:
    fields = {
        "to": Base32Address(USER_ADDRESS, network_id=MAIN_NET_ID),
        "value": 10**18,
        "nonce": 1,
        "gas": 21000,
        "gasPrice": 10**9,
        "storageLimit": 0,
        "epochHeight": 1,
        "chainId": MAIN_NET_ID,
        "data": b"",
    }
    return Transaction(**{**fields, **kwargs}).serialize()


def get_public_key(client) -> bytes:
    return unpack_get_public_key_response(client.get_public_key(path=PATH).data)[1]


def get_signature(client) -> bytes:
    return unpack_vrs_response(client.get_async_response().data)[1]


# Amounts are shown in full, not as 1E-18
def test_sign_tx_small_amounts(backend, scenario_navigator):
    client = ConfluxCommandSender(backend)
    public_key = get_public_key(client)
    transaction = build_tx(value=1, gasPrice=1)
    with client.sign_tx(path=PATH, transaction=transaction):
        scenario_navigator.review_approve()
    assert check_rs_signature_validity(public_key, get_signature(client), transaction)


# The user is told about data sent to a user address, even if it is not shown
def test_sign_tx_hidden_data(backend, scenario_navigator):
    client = ConfluxCommandSender(backend)
    public_key = get_public_key(client)
    transaction = build_tx(data=bytes.fromhex("deadbeef"))
    with client.sign_tx(path=PATH, transaction=transaction):
        scenario_navigator.review_approve()
    assert check_rs_signature_validity(public_key, get_signature(client), transaction)


def test_sign_tx_contract_blind_signing_disabled(backend, navigator, firmware, test_name):
    client = ConfluxCommandSender(backend)
    transaction = build_tx(to=Base32Address(CONTRACT_ADDRESS, network_id=MAIN_NET_ID),
                           data=bytes.fromhex("deadbeef"))
    with pytest.raises(ExceptionRAPDU) as e:
        with client.sign_tx(path=PATH, transaction=transaction):
            refuse_blind_signing(navigator, firmware, "transaction", test_name)
    assert e.value.status == Errors.SW_DENY


def test_sign_tx_contract_blind_signing_enabled(backend, scenario_navigator, navigator, firmware):
    client = ConfluxCommandSender(backend)
    public_key = get_public_key(client)
    enable_setting(navigator, firmware, SETTING_BLIND_SIGNING)
    transaction = build_tx(to=Base32Address(CONTRACT_ADDRESS, network_id=MAIN_NET_ID),
                           data=bytes.fromhex("deadbeef"))
    with client.sign_tx(path=PATH, transaction=transaction):
        scenario_navigator.review_approve_with_warning()
    assert check_rs_signature_validity(public_key, get_signature(client), transaction)


# Data which is not part of the transaction would be signed without being shown
@pytest.mark.parametrize("transaction", [
    build_tx() + b"\x00",
    rlp.encode(rlp.decode(build_tx()) + [b"extra"]),
    b"cfx\x01" + rlp.encode(rlp.decode(build_tx()) + [[], b"extra"]),
    b"cfx\x02" + rlp.encode([b"\x01"] + rlp.decode(build_tx()) + [[], b"extra"]),
], ids=["after_tx", "legacy_field", "2930_field", "1559_field"])
def test_sign_tx_extra_data(backend, transaction):
    backend.exchange(CLA, InsType.SIGN_TX, P1.P1_START, P2.P2_MORE, PACKED_PATH)
    with pytest.raises(ExceptionRAPDU) as e:
        backend.exchange(CLA, InsType.SIGN_TX, P1.P1_START + 1, P2.P2_LAST, transaction)
    assert e.value.status == Errors.SW_TX_PARSING_FAIL


@pytest.mark.parametrize("message, name", [
    # A hash, which is not valid UTF-8
    (bytes(range(0xE0, 0x100)), "hash"),
    # Valid UTF-8, but with a character which cannot be in a text
    (b"pay 1\x00000 CFX", "nul"),
    # Text with characters which are missing from the fonts of the devices
    ("\u8f6c\u8d26 100 CFX \u7ed9 Bob\nCafé".encode(), "unicode"),
    # Text which looks like the escaped form of other characters
    (rb"Bob\u{e9} \t C:\dir", "backslash"),
], ids=["hash", "nul", "unicode", "backslash"])
def test_sign_message_not_ascii(backend, scenario_navigator, message, name):
    client = ConfluxCommandSender(backend)
    public_key = get_public_key(client)
    with client.personal_sign(path=PATH, data=message):
        scenario_navigator.review_approve(test_name=f"test_sign_message_{name}")
    assert check_rs_cfx_prefix_msg_signature_validity(public_key, get_signature(client), message)


def test_sign_eth_message(backend, scenario_navigator):
    client = ConfluxCommandSender(backend)
    public_key = get_public_key(client)
    message = b"Hello, World!"
    backend.exchange(CLA, InsType.ETH_PERSONAL_SIGN, P1.P1_START, P2.P2_MORE, PACKED_PATH)
    with backend.exchange_async(CLA, InsType.ETH_PERSONAL_SIGN, P1.P1_START + 1, P2.P2_LAST, message):
        scenario_navigator.review_approve()
    assert check_rs_prefix_msg_signature_validity(public_key, get_signature(client), message)


def test_sign_eip712_not_ascii(backend, scenario_navigator, navigator, firmware):
    enable_setting(navigator, firmware, SETTING_BLIND_SIGNING)
    define(backend, DOMAIN, field(STRING, b"name"))
    define(backend, b"Test", field(STRING, b"text"), field(STRING, b"nul"), field(STRING, b"backslash"))
    implement(backend, DOMAIN, "Café".encode())
    implement(backend, b"Test", "\u8f6c\u8d26 100 CFX".encode(), b"pay 1\x00000 CFX",
              rb"Bob\u{e9}")
    with ConfluxCommandSender(backend).eip712_sign_new(PATH):
        scenario_navigator.review_approve_with_warning()
    assert backend.last_async_response.status == 0x9000
