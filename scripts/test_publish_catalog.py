"""Run with publisher dependencies: python -m unittest discover -s scripts -p test_publish_catalog.py."""

import base64
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import publish_catalog


class PublishTests(unittest.TestCase):
    def publish(self, client):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in publish_catalog.FILES:
                (root / name).write_bytes(b"catalog fixture")
            env = {
                "CATALOG_ENCRYPTION_KEY": base64.b64encode(b"k" * 32).decode(),
                "CDN_S3_ENDPOINT": "https://s3.example.test",
                "CDN_S3_BUCKET": "courses-test",
                "CDN_ACCESS_KEY_ID": "test",
                "CDN_SECRET_ACCESS_KEY": "test",
                "CDN_PUBLIC_URL": "https://cdn.example.test/courses",
            }
            with patch.dict("os.environ", env), patch.object(
                publish_catalog.boto3, "client", return_value=client
            ), patch.object(Path, "write_text"), patch.object(publish_catalog, "verify_catalog") as verify:
                publish_catalog.publish(root)
                verify.assert_called_once_with(root)

    def test_invalid_database_is_rejected_before_s3_access(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "report.json").write_text(json.dumps({"courses": 1, "terms": ["S27"]}))
            (root / "public.sqlite").write_bytes(b"corrupt database")
            with patch.object(publish_catalog.boto3, "client") as client:
                with self.assertRaises(subprocess.CalledProcessError):
                    publish_catalog.publish(root)
                client.assert_not_called()

    def test_latest_is_uploaded_last_with_all_artifact_metadata(self):
        client = Mock()
        self.publish(client)
        calls = client.put_object.call_args_list
        self.assertEqual(len(calls), 7)
        latest = calls[-1].kwargs
        self.assertEqual(latest["Key"], "sqlite-releases/latest.json")
        self.assertEqual(latest["CacheControl"], "no-store, max-age=0")
        manifest = json.loads(latest["Body"])
        self.assertEqual(set(manifest["files"]), set(publish_catalog.FILES))
        for call, name in zip(calls, publish_catalog.FILES):
            self.assertEqual(call.kwargs["Key"], f"sqlite-releases/{manifest['id']}/{name}.enc")

    def test_failed_artifact_upload_leaves_latest_unchanged(self):
        client = Mock()
        client.put_object.side_effect = [None, RuntimeError("upload failed")]
        with self.assertRaisesRegex(RuntimeError, "upload failed"):
            self.publish(client)
        self.assertTrue(all(
            call.kwargs["Key"] != "sqlite-releases/latest.json"
            for call in client.put_object.call_args_list
        ))


if __name__ == "__main__":
    unittest.main()
