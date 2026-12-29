import pytest
from pathlib import Path
import json
from typing import Optional
import fnmatch
import os

from ragger.error import ExceptionRAPDU
from ragger.navigator import NavigateWithScenario
from ragger.backend import BackendInterface

import application_client.response_parser as ResponseParser
from application_client.command_sender import ConfluxCommandSender, Errors
from application_client.eip712 import InputData
from utils import SETTING_BLIND_SIGNING, enable_setting, recover_message, refuse_blind_signing


BIP32_PATH = "m/44'/503'/0'/0/0"
DEVICE_ADDR: Optional[bytes] = None

def set_wallet_addr(backend: BackendInterface) -> bytes:
    global DEVICE_ADDR

    # don't ask again if we already have it
    if DEVICE_ADDR is None:
        client = ConfluxCommandSender(backend)
        res = client.get_public_key(BIP32_PATH)
        _, DEVICE_ADDR, _ = ResponseParser.pk_addr(res.data, True)


@pytest.fixture(autouse=True)
def init_wallet_addr(backend: BackendInterface):
    """Initialize wallet address before each test"""
    set_wallet_addr(backend)

def eip712_json_path() -> str:
    return f"{os.path.dirname(__file__)}/eip712_input_files"


def input_files() -> list[str]:
    files = []
    for file in os.scandir(eip712_json_path()):
        if fnmatch.fnmatch(file, "*-data.json"):
            files.append(file.path)
    return sorted(files)


@pytest.fixture(name="input_file", params=input_files())
def input_file_fixture(request) -> Path:
    return Path(request.param)
    
def eip712_new_common(scenario_navigator: NavigateWithScenario,
                      data: dict,
                      filters: Optional[dict] = None,
                      snapshots_dirname: Optional[str] = None,
                      with_warning: bool = True) -> bytes:
    app_client = ConfluxCommandSender(scenario_navigator.backend)

    InputData.process_data(app_client, data, filters)
    do_compare = snapshots_dirname is not None
    with app_client.eip712_sign_new(BIP32_PATH):
        if with_warning:
            # Warning screen
            scenario_navigator.review_approve_with_warning(test_name=snapshots_dirname, do_comparison=do_compare)
        else:
            scenario_navigator.review_approve(test_name=snapshots_dirname, do_comparison=do_compare)

    vrs = ResponseParser.signature(app_client.response().data)
    # verify signature
    if "EIP712Domain" in data["types"].keys():
        assert DEVICE_ADDR == recover_message(data, vrs)
    
def test_eip712_new(scenario_navigator: NavigateWithScenario, navigator, firmware, input_file: Path):
    filters = None
    enable_setting(navigator, firmware, SETTING_BLIND_SIGNING)

    with open(input_file, encoding="utf-8") as file:
        data = json.load(file)
        eip712_new_common(scenario_navigator, data, filters)


def send_simple_mail(backend: BackendInterface) -> ConfluxCommandSender:
    client = ConfluxCommandSender(backend)
    with open(f"{eip712_json_path()}/00-simple_mail-data.json", encoding="utf-8") as file:
        InputData.process_data(client, json.load(file), None)
    return client


def test_eip712_blind_signing_disabled(backend, navigator, firmware, test_name):
    client = send_simple_mail(backend)
    with pytest.raises(ExceptionRAPDU) as e:
        with client.eip712_sign_new(BIP32_PATH):
            refuse_blind_signing(navigator, firmware, "message", test_name)
    assert e.value.status == Errors.SW_DENY


def test_eip712_refused(backend, scenario_navigator, navigator, firmware):
    enable_setting(navigator, firmware, SETTING_BLIND_SIGNING)
    client = send_simple_mail(backend)
    with pytest.raises(ExceptionRAPDU) as e:
        with client.eip712_sign_new(BIP32_PATH):
            scenario_navigator.review_reject_with_warning()
    assert e.value.status == Errors.SW_DENY


# Compares the screens of the review
def test_eip712_simple_mail_display(backend, scenario_navigator, navigator, firmware):
    enable_setting(navigator, firmware, SETTING_BLIND_SIGNING)
    client = send_simple_mail(backend)
    with client.eip712_sign_new(BIP32_PATH):
        scenario_navigator.review_approve_with_warning()
    assert client.response().status == 0x9000
