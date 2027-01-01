"""Tests for encrypted FCE source publishing and authenticated downloads."""
import base64
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

import fce_source
from cryptography.exceptions import InvalidTag

CSV = b"Year,Semester,Course ID,Section,Instructor,# Responses,Total # Students,Overall course rate,Hrs Per Week\n2026,Spring,15112,A,Example,4,10,4.5,8\n"
ENV = {
    "CATALOG_ENCRYPTION_KEY": base64.b64encode(b"k" * 32).decode(),
    "CDN_S3_ENDPOINT": "https://s3.example.test", "CDN_S3_BUCKET": "courses",
    "CDN_ACCESS_KEY_ID": "test", "CDN_SECRET_ACCESS_KEY": "test",
    "CDN_PUBLIC_URL": "https://cdn.example.test/courses",
}


class SourceTests(unittest.TestCase):
    def publish(self, client):
        with tempfile.TemporaryDirectory() as directory, patch.dict(os.environ, ENV):
            path = Path(directory) / "fces.csv"
            path.write_bytes(CSV)
            with patch("boto3.client", return_value=client):
                return fce_source.publish(path)

    def test_encrypted_round_trip_and_failed_authentication(self):
        client = Mock()
        manifest = self.publish(client)
        calls = client.put_object.call_args_list
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[-1].kwargs["Key"], "sources/fce/latest.json")
        self.assertEqual(json.loads(calls[-1].kwargs["Body"]), manifest)
        encrypted = calls[0].kwargs["Body"]
        self.assertNotIn(b"Overall course rate", encrypted)
        with patch.dict(os.environ, ENV):
            self.assertEqual(fce_source.decrypt(encrypted, manifest), CSV)
            with self.assertRaises(ValueError):
                fce_source.decrypt(encrypted[:-1] + bytes([encrypted[-1] ^ 1]), manifest)
        with patch.dict(os.environ, {**ENV, "CATALOG_ENCRYPTION_KEY": base64.b64encode(b"x" * 32).decode()}):
            with self.assertRaises(InvalidTag):
                fce_source.decrypt(encrypted, manifest)

    def test_failed_upload_never_advances_source_manifest(self):
        client = Mock()
        client.put_object.side_effect = RuntimeError("upload failed")
        with self.assertRaisesRegex(RuntimeError, "upload failed"):
            self.publish(client)
        self.assertEqual(client.put_object.call_count, 1)
        self.assertNotEqual(client.put_object.call_args.kwargs["Key"], "sources/fce/latest.json")

    def test_fetch_restricts_plaintext_and_preserves_previous_file_on_failure(self):
        client = Mock()
        manifest = self.publish(client)
        encrypted = client.put_object.call_args_list[0].kwargs["Body"]
        with tempfile.TemporaryDirectory() as directory, patch.dict(os.environ, ENV):
            output = Path(directory) / "fces.csv"
            with patch.object(fce_source, "download", side_effect=[json.dumps(manifest).encode(), encrypted]):
                fce_source.fetch(output, "https://cdn.example.test/latest.json")
            self.assertEqual(output.read_bytes(), CSV)
            self.assertEqual(output.stat().st_mode & 0o777, 0o600)
            with patch.object(fce_source, "download", side_effect=[json.dumps(manifest).encode(), b"bad"]):
                with self.assertRaises(ValueError):
                    fce_source.fetch(output, "https://cdn.example.test/latest.json")
            self.assertEqual(output.read_bytes(), CSV)


if __name__ == "__main__":
    unittest.main()
