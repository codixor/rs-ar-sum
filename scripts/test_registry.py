"""Offline checks for retries after a partial publication."""

import contextlib
import hashlib
import io
import json
import os
import tarfile
import unittest
from unittest.mock import patch
from urllib.error import HTTPError

os.environ.update(GITHUB_REF_NAME="v1.2.3", GITHUB_SHA="a" * 40)
import registry


class RegistryTests(unittest.TestCase):
    def test_only_missing_version_allows_upload(self):
        missing = HTTPError(registry.API, 404, "missing", {}, None)
        denied = HTTPError(registry.API, 403, "denied", {}, None)
        with patch.object(registry.sys, "argv", ["registry.py", "probe"]):
            with patch.object(registry, "fetch", side_effect=denied):
                with self.assertRaises(HTTPError):
                    registry.main()
            for result, expected in [(missing, "publish=true"), (b"{}", "publish=false")]:
                output = io.StringIO()
                with patch.object(registry, "fetch", side_effect=[result]):
                    with contextlib.redirect_stdout(output):
                        registry.main()
                self.assertEqual(output.getvalue().strip(), expected)

    def test_existing_archive_must_match_both_registries_and_commit(self):
        data = io.BytesIO()
        vcs = json.dumps({"git": {"sha1": os.environ["GITHUB_SHA"]}}).encode()
        with tarfile.open(fileobj=data, mode="w:gz") as archive:
            info = tarfile.TarInfo("rs-ar-sum-1.2.3/.cargo_vcs_info.json")
            info.size = len(vcs)
            archive.addfile(info, io.BytesIO(vcs))
        payload = data.getvalue()
        digest = hashlib.sha256(payload).hexdigest()
        version = dict(num="1.2.3", crate="rs-ar-sum", yanked=False, checksum=digest)
        entry = dict(vers="1.2.3", yanked=False, cksum=digest)

        def verify(v, e):
            replies = [json.dumps({"version": v}).encode(), json.dumps(e).encode(), payload]
            with patch.object(registry, "fetch", side_effect=replies):
                return registry.verify()

        self.assertEqual(verify(version, entry), payload)
        for v, e in [
            (dict(version, yanked=True), entry),
            (version, dict(entry, yanked=True)),
            (dict(version, checksum="wrong"), entry),
            (version, dict(entry, cksum="wrong")),
        ]:
            with self.assertRaises(ValueError):
                verify(v, e)
        with patch.dict(os.environ, GITHUB_SHA="b" * 40):
            with self.assertRaises(ValueError):
                verify(version, entry)


if __name__ == "__main__":
    unittest.main()
