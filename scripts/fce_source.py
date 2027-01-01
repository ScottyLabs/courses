#!/usr/bin/env python3
"""Publish an encrypted FCE CSV or fetch/decrypt it for a local catalog build."""

import argparse
import base64
import csv
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import tempfile
from urllib.request import Request, urlopen
import uuid

from cryptography.hazmat.primitives.ciphers.aead import AESGCM

DEFAULT_MANIFEST = "https://cdn.scottylabs.org/courses/sources/fce/latest.json"
CONTEXT = b"courses-fce-source-v1"
MAX_BYTES = 128 * 1024 * 1024
REQUIRED = {"Year", "Semester", "Course ID", "Section", "Instructor", "# Responses", "Total # Students", "Overall course rate", "Hrs Per Week"}


def cipher():
    key = base64.b64decode(os.environ["CATALOG_ENCRYPTION_KEY"], validate=True)
    if len(key) != 32:
        raise ValueError("CATALOG_ENCRYPTION_KEY must contain exactly 32 bytes")
    return AESGCM(key)


def validate_csv(plain):
    reader = csv.DictReader(io.StringIO(plain.decode("utf-8-sig")))
    if not REQUIRED.issubset(reader.fieldnames or []):
        raise ValueError("Invalid FCE CSV headers")
    rows = 0
    for row in reader:
        if row["Semester"] not in {"Fall", "Spring", "Summer"}:
            raise ValueError("Invalid FCE semester")
        int(row["Year"])
        rows += 1
    if rows == 0:
        raise ValueError("FCE source is empty")
    return rows


def publish(path):
    import boto3

    plain = path.read_bytes()
    if len(plain) > MAX_BYTES:
        raise ValueError("FCE source is too large")
    rows = validate_csv(plain)
    nonce = os.urandom(12)
    encrypted = nonce + cipher().encrypt(nonce, gzip.compress(plain, mtime=0), CONTEXT)
    release_id = str(uuid.uuid4())
    key = f"sources/fce/{release_id}/fces.csv.enc"
    manifest = {
        "id": release_id,
        "url": os.environ["CDN_PUBLIC_URL"].rstrip("/") + "/" + key,
        "sha256": hashlib.sha256(encrypted).hexdigest(), "bytes": len(encrypted),
        "plain_sha256": hashlib.sha256(plain).hexdigest(), "plain_bytes": len(plain),
        "rows": rows,
    }
    client = boto3.client("s3", endpoint_url=os.environ["CDN_S3_ENDPOINT"],
        aws_access_key_id=os.environ["CDN_ACCESS_KEY_ID"],
        aws_secret_access_key=os.environ["CDN_SECRET_ACCESS_KEY"], region_name="us-east-1")
    client.put_object(Bucket=os.environ["CDN_S3_BUCKET"], Key=key, Body=encrypted,
        ContentType="application/octet-stream", CacheControl="public, max-age=31536000, immutable")
    client.put_object(Bucket=os.environ["CDN_S3_BUCKET"], Key="sources/fce/latest.json",
        Body=(json.dumps(manifest, indent=2) + "\n").encode(), ContentType="application/json",
        CacheControl="no-store, max-age=0")
    print(f"Published encrypted FCE source {release_id}: {rows:,} rows")
    return manifest


def download(url, limit):
    if not url.startswith("https://"):
        raise ValueError("FCE source downloads require HTTPS")
    # nosemgrep: python.lang.security.audit.dynamic-urllib-use-detected.dynamic-urllib-use-detected
    with urlopen(Request(url, headers={"Cache-Control": "no-cache"}), timeout=60) as response:
        data = response.read(limit + 1)
    if len(data) > limit:
        raise ValueError("FCE download exceeded its size limit")
    return data


def decrypt(encrypted, manifest):
    if len(encrypted) != manifest["bytes"] or hashlib.sha256(encrypted).hexdigest() != manifest["sha256"]:
        raise ValueError("FCE ciphertext checksum mismatch")
    compressed = cipher().decrypt(encrypted[:12], encrypted[12:], CONTEXT)
    expected = manifest["plain_bytes"]
    if not isinstance(expected, int) or not 0 < expected <= MAX_BYTES:
        raise ValueError("Invalid FCE plaintext size")
    with gzip.GzipFile(fileobj=io.BytesIO(compressed)) as source:
        plain = source.read(expected + 1)
    if len(plain) != expected or hashlib.sha256(plain).hexdigest() != manifest["plain_sha256"]:
        raise ValueError("FCE plaintext checksum mismatch")
    if validate_csv(plain) != manifest["rows"]:
        raise ValueError("FCE source row count mismatch")
    return plain


def fetch(output, manifest_url):
    manifest = json.loads(download(manifest_url, 64 * 1024))
    plain = decrypt(download(manifest["url"], MAX_BYTES), manifest)
    output.parent.mkdir(parents=True, exist_ok=True)
    # Restrict plaintext to this user and replace the destination only after verification.
    with tempfile.NamedTemporaryFile(dir=output.parent, delete=False) as stream:
        temporary = Path(stream.name)
        try:
            stream.write(plain)
            stream.close()
            os.replace(temporary, output)
        finally:
            temporary.unlink(missing_ok=True)
    print(f"Fetched verified FCE source {manifest['id']}: {manifest['rows']:,} rows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    publish_args = actions.add_parser("publish")
    publish_args.add_argument("--csv", type=Path, required=True)
    fetch_args = actions.add_parser("fetch")
    fetch_args.add_argument("--output", type=Path, required=True)
    fetch_args.add_argument("--manifest-url", default=os.environ.get("FCE_MANIFEST_URL", DEFAULT_MANIFEST))
    args = parser.parse_args()
    if args.action == "publish":
        publish(args.csv)
    else:
        fetch(args.output, args.manifest_url)
