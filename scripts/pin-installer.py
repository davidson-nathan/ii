"""Inject bootstrap hashes into the published installer before signing its manifest."""
import hashlib
from pathlib import Path
import re
import sys

artifacts = Path(sys.argv[1])
pins = []
seen = set()
for archive in sorted(artifacts.rglob("ii-*.tar.gz")):
    if not re.fullmatch(r"[a-zA-Z0-9._+-]+", archive.name) or archive.name in seen:
        raise SystemExit("Invalid or duplicate archive name")
    seen.add(archive.name)
    digest = hashlib.file_digest(archive.open("rb"), "sha256").hexdigest()
    pins.append(f"        {archive.name}) echo '{digest}' ;;")
if not pins:
    raise SystemExit("No archives to pin")
installer = artifacts / "install.sh"
text = installer.read_text()
marker = "        # RELEASE_ARCHIVE_PINS"
if text.count(marker) != 1:
    raise SystemExit("Missing pin marker")
installer.write_text(text.replace(marker, "\n".join(pins)))
