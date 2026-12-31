"""Reject private material in commit candidates and in the optional release bundle."""
import argparse
from pathlib import Path
import re
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--dist", action="store_true", help="scan the compiled site too")
args = parser.parse_args()
local = rb"(?i)(?:(?<![a-z0-9_])[a-z]:[\\/][a-z0-9._~-]|/(?:home|users|mnt|offload|workspace|private|tmp|var|opt|root)/[a-z0-9._~-])"
secret = rb"(?i)-----BEGIN [A-Z ]*PRIVATE KEY-----|gh[pousr]_[a-z0-9]{25,}|github_pat_[a-z0-9_]{25,}|AKIA[A-Z0-9]{16}"
email = rb"[a-zA-Z0-9._+%-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}"
phone = rb"(?<!\d)01[016789][- ]\d{3,4}[- ]\d{4}(?!\d)"
url = rb"(?i)(?:https?|ftp|file|wss?)" + rb":/{2}|\b(?:href|src)\s*=\s*['\"]/{2}"
checks = {"local path": local, "credential": secret, "email": email, "phone": phone, "absolute URL": url}
paths = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"])
paths = set(map(Path, filter(None, paths.decode().split("\0"))))
# Inspect ignored directive files too, without traversing tooling/build output.
for top in [Path("."), *[p for p in Path(".").iterdir() if p.is_dir() and not p.name.startswith(".") and p.name not in {"target", "dist"}]]:
    paths.update(top.glob("CLAUDE.md"))
    paths.update(top.glob("TASK*.md"))
def clean_gif(data):
    """Parse GIF block boundaries; compressed pixels can contain marker bytes."""
    if not data.startswith(b"GIF89a") or len(data) < 14:
        return False
    def palette(flags):
        return 3 * (2 << (flags & 7)) if flags & 128 else 0
    def subblocks(i):
        while data[i]:
            i += 1 + data[i]
        return i + 1
    try:
        i = 13 + palette(data[10])
        frames = 0
        while i < len(data):
            kind = data[i]
            if kind == 0x3B:
                return i + 1 == len(data) and frames >= 2
            if kind == 0x2C:
                i = subblocks(i + 11 + palette(data[i + 9]))
                frames += 1
            elif kind == 0x21 and data[i+1] == 0xF9:
                i = subblocks(i + 2)
            elif kind == 0x21 and data[i:i+19].startswith(b"\x21\xff\x0bNETSCAPE2.0\x03\x01") and data[i+18] == 0:
                i += 19
            else:
                return False
    except IndexError:
        pass
    return False

bad = []
for p in sorted(paths):
    if p.name.lower() == "claude.md" or re.fullmatch(r"task.*\.md", p.name.lower()):
        bad.append((p, "forbidden filename"))
        continue
    if not p.exists():
        continue
    if p.is_symlink():
        bad.append((p, "symlink"))
        continue
    data = p.read_bytes()
    if p.as_posix() == "media/demo.gif":
        if not clean_gif(data):
            bad.append((p, "GIF header or comment"))
        continue
    try:
        data.decode("utf-8")
    except UnicodeError:
        bad.append((p, "unexpected binary"))
        continue
    for label, regex in checks.items():
        if re.search(regex, data):
            bad.append((p, label))
if args.dist:
    dist = Path("dist")
    if not (dist / "index.html").is_file() or len(list(dist.glob("*.wasm"))) != 1:
        bad.append((dist, "expected one WASM and an index"))
    for p in dist.iterdir() if dist.is_dir() else []:
        data = p.read_bytes()
        if p.suffix == ".wasm":
            # Rust's /rustc/<toolchain digest> is a virtual source-map prefix.
            for label in ("local path", "credential"):
                if re.search(checks[label], data):
                    bad.append((p, label))
        elif p.suffix in {".js", ".css", ".html"}:
            for label, regex in checks.items():
                if re.search(regex, data):
                    bad.append((p, label))
            if p.suffix == ".html" and re.search(rb"<script\b(?![^>]*\bsrc=)[^>]*>", data):
                bad.append((p, "inline script"))
for p, why in bad:
    print(f"{p}: {why}")
if bad:
    raise SystemExit(1)
print("Privacy check passed")
