from pathlib import Path
from hashlib import sha256
from sha3 import keccak_256

from ecdsa.curves import SECP256k1
from ecdsa.keys import VerifyingKey
from ecdsa.util import sigdecode_der, sigdecode_string
from eth_account import Account
from eth_account.messages import encode_defunct, encode_typed_data
from ragger.navigator import NavIns, NavInsID


ROOT_SCREENSHOT_PATH = Path(__file__).parent.resolve()

PREFIX = b"\x19Ethereum Signed Message:\n"
CONFLUX_PREFIX = b"\x19Conflux Signed Message:\n"

# Check if a des signature of a given message is valid
def check_signature_validity(public_key: bytes, signature: bytes, message: bytes) -> bool:
    pk: VerifyingKey = VerifyingKey.from_string(
        public_key,
        curve=SECP256k1,
        hashfunc=sha256
    )
    return pk.verify(signature=signature,
                     data=message,
                     hashfunc=keccak_256,
                     sigdecode=sigdecode_der)

def check_rs_signature_validity(public_key: bytes, signature: bytes, message: bytes) -> bool:
    pk: VerifyingKey = VerifyingKey.from_string(
        public_key,
        curve=SECP256k1,
        hashfunc=sha256
    )
    return pk.verify(signature=signature,
                     data=message,
                     hashfunc=keccak_256,
                     sigdecode=sigdecode_string)


# Check if a signature of a given message is valid
# signature is r+s (not der encoded)
def check_rs_prefix_msg_signature_validity(public_key: bytes, signature: bytes, message: bytes) -> bool:
    pk: VerifyingKey = VerifyingKey.from_string(
        public_key,
        curve=SECP256k1,
        hashfunc=sha256
    )
    message = PREFIX + str(len(message)).encode() + message
    return pk.verify(signature=signature,
                     data=message,
                     hashfunc=keccak_256,
                     sigdecode=sigdecode_string)
    
def check_rs_cfx_prefix_msg_signature_validity(public_key: bytes, signature: bytes, message: bytes) -> bool:
    pk: VerifyingKey = VerifyingKey.from_string(
        public_key,
        curve=SECP256k1,
        hashfunc=sha256
    )
    message = CONFLUX_PREFIX + str(len(message)).encode() + message
    return pk.verify(signature=signature,
                     data=message,
                     hashfunc=keccak_256,
                     sigdecode=sigdecode_string)

def recover_message(msg, vrs: tuple[int, int, int]) -> bytes:
    if isinstance(msg, dict):  # EIP-712
        smsg = encode_typed_data(full_message=msg)
    else:  # EIP-191
        smsg = encode_defunct(primitive=msg)
    addr = Account.recover_message(smsg, vrs)
    return bytes.fromhex(addr[2:])


# Settings of the app, in the order in which they are shown
SETTING_BLIND_SIGNING = 0
SETTING_DISPLAY_DATA = 1

# Position of the switch of each setting on touch devices
SETTINGS_POSITIONS = {
    "stax": [(200, 113), (200, 293)],
    "flex": [(200, 113), (200, 293)],
    "apex_p": [(264, 95), (264, 215)],
}


def enable_setting(navigator, firmware, setting: int) -> None:
    """Switch on a setting which is off, from the home screen, and go back to it."""
    if firmware.device.startswith("nano"):
        instructions = [NavInsID.RIGHT_CLICK, NavInsID.BOTH_CLICK]
        instructions += [NavInsID.RIGHT_CLICK] * setting
        instructions += [NavInsID.BOTH_CLICK]
        instructions += [NavInsID.RIGHT_CLICK] * (2 - setting)
        instructions += [NavInsID.BOTH_CLICK, NavInsID.LEFT_CLICK]
    else:
        position = SETTINGS_POSITIONS[firmware.device][setting]
        instructions = [NavInsID.USE_CASE_HOME_SETTINGS,
                        NavIns(NavInsID.TOUCH, position),
                        NavInsID.USE_CASE_SUB_SETTINGS_EXIT]
    navigator.navigate(instructions,
                       screen_change_before_first_instruction=False,
                       screen_change_after_last_instruction=False)


def refuse_blind_signing(navigator, firmware, item: str, test_name: str) -> None:
    """Check the screen telling that `item` requires blind signing, then refuse to enable it."""
    if firmware.device.startswith("nano"):
        navigator.navigate_until_text_and_compare(NavInsID.RIGHT_CLICK,
                                                  [NavInsID.BOTH_CLICK],
                                                  f"Reject {item}",
                                                  ROOT_SCREENSHOT_PATH,
                                                  test_name,
                                                  screen_change_after_last_instruction=False)
    else:
        navigator.navigate_and_compare(ROOT_SCREENSHOT_PATH,
                                       test_name,
                                       [NavInsID.USE_CASE_CHOICE_REJECT],
                                       screen_change_after_last_instruction=False)
