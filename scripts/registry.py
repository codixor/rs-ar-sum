"""Check an existing upload before retrying, or verify and save the release asset."""

import hashlib
import io
import json
import os
from pathlib import Path
import sys
import tarfile
import time
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

NAME = "rs-ar-sum"
VERSION = os.environ["GITHUB_REF_NAME"].removeprefix("v")
FILE = f"{NAME}-{VERSION}.crate"
API = f"https://crates.io/api/v1/crates/{NAME}/{VERSION}"


def fetch(url):
    req = Request(url, headers={"User-Agent": "codixor/rs-ar-sum release"})
    with urlopen(req, timeout=30) as response:
        return response.read()


def verify():
    version = json.loads(fetch(API))["version"]
    if version["num"] != VERSION or version["crate"] != NAME or version["yanked"]:
        raise ValueError("Wrong or yanked registry version")
    rows = fetch(f"https://index.crates.io/rs/-a/{NAME}").splitlines()
    entry = next((v for v in map(json.loads, rows) if v["vers"] == VERSION), None)
    if entry is None:
        raise LookupError("Waiting for Cargo index propagation")
    data = fetch(f"https://static.crates.io/crates/{NAME}/{FILE}")
    digest = hashlib.sha256(data).hexdigest()
    if entry["yanked"] or digest != entry["cksum"] or digest != version["checksum"]:
        raise ValueError("Yanked index entry or package checksum mismatch")
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        vcs = json.load(archive.extractfile(f"{NAME}-{VERSION}/.cargo_vcs_info.json"))
    if vcs["git"]["sha1"] != os.environ["GITHUB_SHA"] or vcs["git"].get("dirty"):
        raise ValueError("Published crate came from a different or dirty commit")
    print(f"Verified {FILE} SHA-256 {digest}")
    return data


def main():
    if sys.argv[1:] == ["probe"]:
        try:
            fetch(API)
        except HTTPError as error:
            if error.code != 404:
                raise
            print("publish=true")
            return
        # The verification step still checks the existing version before GitHub release.
        print("publish=false")
        return
    if sys.argv[1:] != ["verify"]:
        raise SystemExit("Expected probe or verify")
    for attempt in range(12):
        try:
            data = verify()
            break
        except (URLError, TimeoutError, LookupError) as error:
            if attempt == 11:
                raise
            print(error, flush=True)
            time.sleep(10)
    Path("target").mkdir(exist_ok=True)
    (Path("target") / FILE).write_bytes(data)


if __name__ == "__main__":
    main()
