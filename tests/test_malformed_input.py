"""Malformed or oversized input must be refused with a status word, and never exit the app."""
import struct

import pytest
from ragger.bip import pack_derivation_path
from ragger.error import ExceptionRAPDU
from ragger.navigator import NavInsID

from application_client.command_sender import CLA, P1, P2, ConfluxCommandSender, Errors, InsType
from application_client.response_unpacker import unpack_get_app_name_response

PATH = pack_derivation_path("m/44'/503'/0'/0/0")
DOMAIN = b"EIP712Domain"

# P2 of the EIP-712 commands
NAME = 0x00
FIELD = 0xFF

# Type ids of the EIP-712 field definitions
CUSTOM, INT, UINT, _, BOOL, STRING, FIXED_BYTES, DYN_BYTES = range(8)

MAX_MESSAGE_CHUNKS = 0x20


def send(backend, ins, p1=0, p2=0, data=b"") -> int:
    """Send an APDU and return its status word, whether it is an error or not."""
    try:
        return backend.exchange(CLA, ins, p1, p2, data).status
    except ExceptionRAPDU as e:
        return e.status


def assert_alive(backend):
    response = ConfluxCommandSender(backend).get_app_name()
    assert unpack_get_app_name_response(response.data) == "conflux"


def field(type_id: int, name: bytes, size=None, custom=None, array_levels=0) -> bytes:
    """Encode the definition of a struct field."""
    data = bytes([type_id | (0x40 if size is not None else 0) | (0x80 if array_levels else 0)])
    if custom is not None:
        data += bytes([len(custom)]) + custom
    if size is not None:
        data += bytes([size])
    if array_levels:
        data += bytes([array_levels]) + b"\x00" * array_levels
    return data + bytes([len(name)]) + name


def value(raw: bytes) -> bytes:
    return struct.pack(">H", len(raw)) + raw


def define(backend, name: bytes, *fields: bytes):
    assert send(backend, InsType.EIP712_SEND_STRUCT_DEFINITION, 0, NAME, name) == 0x9000
    for f in fields:
        assert send(backend, InsType.EIP712_SEND_STRUCT_DEFINITION, 0, FIELD, f) == 0x9000


def implement(backend, name: bytes, *values: bytes):
    assert send(backend, InsType.EIP712_SEND_STRUCT_IMPLEMENTATION, 0, NAME, name) == 0x9000
    for v in values:
        assert send(backend, InsType.EIP712_SEND_STRUCT_IMPLEMENTATION, 0, FIELD, value(v)) == 0x9000


def sign_712(backend) -> int:
    return send(backend, InsType.SIGN_EIP712, 0, 1, PATH)


@pytest.mark.parametrize("data", [b"", b"\x00\x00\x00"])
def test_public_key_display_without_chain_id(backend, data):
    assert send(backend, InsType.GET_PUBLIC_KEY, P1.P1_CONFIRM, 0, data) == Errors.SW_WRONG_APDU_LENGTH
    assert_alive(backend)


@pytest.mark.parametrize("path, status", [
    ("m/44'/60'/0'/0/0", Errors.SW_KEY_DERIVE_FAIL),
    ("m/44'/503/0'/0/0", Errors.SW_KEY_DERIVE_FAIL),
    ("m/44'", Errors.SW_KEY_DERIVE_FAIL),
    ("m/44'/503'" + "/0" * 9, Errors.SW_WRONG_APDU_LENGTH),
])
def test_forbidden_path(backend, path, status):
    data = pack_derivation_path(path)
    assert send(backend, InsType.GET_PUBLIC_KEY, 0, 0, data) == status
    for ins in (InsType.SIGN_TX, InsType.PERSONAL_SIGN, InsType.ETH_PERSONAL_SIGN):
        assert send(backend, ins, P1.P1_START, P2.P2_MORE, data) == status
    assert send(backend, InsType.SIGN_EIP712, 0, 1, data) == status
    assert_alive(backend)


@pytest.mark.parametrize("ins", [InsType.SIGN_TX, InsType.PERSONAL_SIGN, InsType.ETH_PERSONAL_SIGN])
def test_sign_without_path(backend, ins):
    assert send(backend, ins, P1.P1_START + 1, P2.P2_LAST, b"abcde") == Errors.SW_BAD_STATE
    assert_alive(backend)


SIGN_COMMANDS = [InsType.SIGN_TX, InsType.PERSONAL_SIGN, InsType.ETH_PERSONAL_SIGN]


# A request can only be continued by the command which started it
@pytest.mark.parametrize("ins", SIGN_COMMANDS)
def test_sign_continued_by_another_command(backend, ins):
    for other in SIGN_COMMANDS:
        if other != ins:
            assert send(backend, ins, P1.P1_START, P2.P2_MORE, PATH) == 0x9000
            assert send(backend, other, 1, P2.P2_LAST, b"abcde") == Errors.SW_BAD_STATE
            # The first request is forgotten
            assert send(backend, ins, 1, P2.P2_LAST, b"abcde") == Errors.SW_BAD_STATE


# A request cannot be continued once it is reviewed, nor its path used for another one
def test_sign_after_review(backend, scenario_navigator, navigator, firmware):
    assert send(backend, InsType.ETH_PERSONAL_SIGN, P1.P1_START, P2.P2_MORE, PATH) == 0x9000
    with backend.exchange_async(CLA, InsType.ETH_PERSONAL_SIGN, 1, P2.P2_LAST, b"Hello"):
        scenario_navigator.review_approve(do_comparison=False)
    # Commands are refused while the result of the review is shown: dismiss it
    is_nano = firmware.device.startswith("nano")
    navigator.navigate([NavInsID.BOTH_CLICK if is_nano else NavInsID.USE_CASE_STATUS_DISMISS],
                       screen_change_before_first_instruction=False,
                       screen_change_after_last_instruction=False)
    for ins in SIGN_COMMANDS:
        assert send(backend, ins, 1, P2.P2_LAST, b"abcde") == Errors.SW_BAD_STATE


def test_sign_after_error(backend):
    assert send(backend, InsType.SIGN_TX, P1.P1_START, P2.P2_MORE, PATH) == 0x9000
    assert send(backend, InsType.SIGN_TX, 1, P2.P2_LAST, b"abcde") == Errors.SW_TX_PARSING_FAIL
    for ins in SIGN_COMMANDS:
        assert send(backend, ins, 1, P2.P2_LAST, b"abcde") == Errors.SW_BAD_STATE


@pytest.mark.parametrize("ins", [InsType.PERSONAL_SIGN, InsType.ETH_PERSONAL_SIGN])
def test_message_too_long(backend, ins):
    assert send(backend, ins, P1.P1_START, P2.P2_MORE, PATH) == 0x9000
    for chunk in range(1, MAX_MESSAGE_CHUNKS + 1):
        status = send(backend, ins, chunk, P2.P2_MORE, b"a" * 255)
        if status != 0x9000:
            break
    # Refused by a chunk, or by the review if all of the chunks could be stored
    if status == 0x9000:
        status = send(backend, ins, MAX_MESSAGE_CHUNKS, P2.P2_LAST, b"a")
    assert status == Errors.SW_WRONG_TX_LENGTH
    assert_alive(backend)
    # The message is forgotten
    assert send(backend, ins, 1, P2.P2_LAST, b"a") == Errors.SW_BAD_STATE


def test_message_with_nul(backend):
    assert send(backend, InsType.ETH_PERSONAL_SIGN, P1.P1_START, P2.P2_MORE, PATH) == 0x9000
    status = send(backend, InsType.ETH_PERSONAL_SIGN, 1, P2.P2_LAST, b"pay 1\x00000 CFX")
    assert status == Errors.SW_TX_DISPLAY_FAIL
    assert_alive(backend)


def test_eip712_without_message(backend):
    assert sign_712(backend) == Errors.SW_BAD_STATE
    assert_alive(backend)


def test_eip712_unknown_domain_field(backend):
    define(backend, DOMAIN, field(STRING, b"foo"))
    define(backend, b"Test", field(BOOL, b"ok"))
    implement(backend, DOMAIN, b"x")
    status = send(backend, InsType.EIP712_SEND_STRUCT_IMPLEMENTATION, 0, NAME, b"Test")
    assert status == Errors.SW_INVALID_DATA
    assert_alive(backend)


@pytest.mark.parametrize("type_id", [INT, UINT, FIXED_BYTES])
@pytest.mark.parametrize("size", [0, 33, 255])
def test_eip712_invalid_type_size(backend, type_id, size):
    define(backend, DOMAIN)
    status = send(backend, InsType.EIP712_SEND_STRUCT_DEFINITION, 0, FIELD, field(type_id, b"a", size))
    assert status == Errors.SW_INVALID_DATA
    assert_alive(backend)


@pytest.mark.parametrize("more, data", [
    # Declares 10 bytes, but sends 3 in a last chunk
    (0, b"\x00\x0aabc"),
    # Declares 1 byte and sends it, but announces another chunk
    (1, b"\x00\x01a"),
    # Declares 1 byte, but sends 3
    (0, b"\x00\x01abc"),
], ids=["too_short", "complete_but_more", "too_long"])
def test_eip712_wrong_value_length(backend, more, data):
    define(backend, DOMAIN, field(STRING, b"name"))
    implement(backend, DOMAIN)
    status = send(backend, InsType.EIP712_SEND_STRUCT_IMPLEMENTATION, more, FIELD, data)
    assert status == Errors.SW_WRONG_DATA_LENGTH
    assert_alive(backend)


@pytest.mark.parametrize("definition, raw", [
    (field(BOOL, b"a"), b""),
    (field(BOOL, b"a"), b"\x02"),
    (field(BOOL, b"a"), b"\x00\x01"),
    (field(INT, b"a", 1), b"\x01\x02"),
    (field(UINT, b"a", 32), b"\x01" * 33),
    (field(FIXED_BYTES, b"a", 4), b""),
    (field(STRING, b"a"), b"\xff"),
    (field(STRING, b"a"), b"pay 1\x00000 CFX"),
], ids=["empty_bool", "bool_2", "long_bool", "long_int", "long_uint", "empty_bytes4", "not_utf8", "nul"])
def test_eip712_invalid_value(backend, definition, raw):
    define(backend, DOMAIN, field(STRING, b"name"))
    define(backend, b"Test", definition)
    implement(backend, DOMAIN, b"x")
    implement(backend, b"Test", raw)
    assert sign_712(backend) == Errors.SW_TX_DISPLAY_FAIL
    assert_alive(backend)
    # The message is forgotten
    assert sign_712(backend) == Errors.SW_BAD_STATE


@pytest.mark.parametrize("types", [
    # A type which contains itself
    {b"Test": [field(CUSTOM, b"a", custom=b"Test")]},
    # Two types which contain each other
    {b"Test": [field(CUSTOM, b"a", custom=b"B")], b"B": [field(CUSTOM, b"b", custom=b"Test", array_levels=1)]},
    # An undefined type
    {b"Test": [field(CUSTOM, b"a", custom=b"Missing")]},
    # Too many array levels
    {b"Test": [field(BOOL, b"a", array_levels=200)]},
    # Few types, but 2^12 fields in total
    {b"Test": [field(CUSTOM, b"a", custom=b"T0"), field(CUSTOM, b"b", custom=b"T0")],
     **{b"T%d" % i: [field(CUSTOM, b"a", custom=b"T%d" % (i + 1)), field(CUSTOM, b"b", custom=b"T%d" % (i + 1))]
        for i in range(12)},
     b"T12": [field(BOOL, b"a")]},
], ids=["recursive", "mutually_recursive", "undefined", "array_levels", "exponential"])
def test_eip712_invalid_types(backend, types):
    define(backend, DOMAIN, field(STRING, b"name"))
    for name, fields in types.items():
        define(backend, name, *fields)
    implement(backend, DOMAIN, b"x")
    implement(backend, b"Test")
    assert sign_712(backend) == Errors.SW_TX_DISPLAY_FAIL
    assert_alive(backend)


def test_eip712_too_long(backend):
    define(backend, DOMAIN, field(STRING, b"name"))
    define(backend, b"Test", field(DYN_BYTES, b"a"))
    implement(backend, DOMAIN, b"x")
    implement(backend, b"Test")
    # Declares 65535 bytes, sent in several chunks
    status = send(backend, InsType.EIP712_SEND_STRUCT_IMPLEMENTATION, 1, FIELD, b"\xff\xff" + b"a" * 253)
    for _ in range(100):
        if status != 0x9000:
            break
        status = send(backend, InsType.EIP712_SEND_STRUCT_IMPLEMENTATION, 1, FIELD, b"a" * 255)
    assert status == Errors.SW_WRONG_TX_LENGTH
    assert_alive(backend)
