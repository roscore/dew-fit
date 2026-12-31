"""Remove host provenance emitted by dependencies; retain Trunk's integrity checks."""
import base64
import hashlib
import os
from pathlib import Path
import re

stage = Path(os.environ["TRUNK_STAGING_DIR"])
html = stage / "index.html"
page = html.read_bytes()
for asset in [*stage.glob("dew-fit-*.js"), *stage.glob("*.wasm")]:
    before = asset.read_bytes()
    if asset.suffix == ".wasm":
        # Panic source locations are byte strings in data segments. Preserve all
        # offsets and lengths; the location's basename and line stay useful.
        path = rb"(?i)(?:[a-z]:[\\/]|/(?:home|users|mnt|offload|workspace|private|tmp|var|opt|root)/)[-a-z0-9_./\\ ]+?\.rs(?=[^a-zA-Z0-9_]|$)"
        def redact(match):
            full = match.group()
            name = re.split(rb"[\\/]", full)[-1]
            return b"_" * (len(full) - len(name)) + name
        after = re.sub(path, redact, before)
    else:
        scheme = rb"https?" + rb":/{2}"
        after = re.sub(rb"(?m)^\s*// " + scheme + rb"[^\r\n]*", b"", before)
    if after == before:
        continue
    def integrity(data):
        return b"sha384-" + base64.b64encode(hashlib.sha384(data).digest())
    if integrity(before) not in page:
        raise SystemExit("Missing Trunk integrity for " + asset.name)
    page = page.replace(integrity(before), integrity(after))
    asset.write_bytes(after)
html.write_bytes(page)
