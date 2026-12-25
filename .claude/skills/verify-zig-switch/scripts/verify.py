#!/usr/bin/env python3
import argparse
import json
import platform
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path


def run_cmd(cmd):
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    return {
        "cmd": cmd,
        "returncode": proc.returncode,
        "stdout": proc.stdout,
        "stderr": proc.stderr,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="End-to-end verification for zig-switch-rs")
    parser.add_argument("--bin", required=True, help="Path to compiled zigswitch binary")
    args = parser.parse_args()

    binary = Path(args.bin).resolve()
    if not binary.exists():
        print(f"Missing binary: {binary}", file=sys.stderr)
        return 1

    evidence_dir = Path("artifacts/verify-evidence")
    evidence_dir.mkdir(parents=True, exist_ok=True)
    report_path = evidence_dir / "verify-report.json"

    scratch = Path(tempfile.mkdtemp(prefix="verify-zig-switch-"))
    steps = []
    try:
        bm_fixture = scratch / "Bookmarks"
        bm_fixture.write_text(
            json.dumps(
                {
                    "roots": {
                        "bookmark_bar": {
                            "type": "folder",
                            "children": [
                                {"type": "url", "name": "Rust Lang", "url": "https://rust-lang.org"},
                                {
                                    "type": "folder",
                                    "name": "Tools",
                                    "children": [
                                        {"type": "url", "name": "GitHub", "url": "https://github.com"}
                                    ],
                                },
                            ],
                        }
                    }
                }
            ),
            encoding="utf-8",
        )

        def check(argv, expect_rc=0, expect_sub=None):
            res = run_cmd(argv)
            steps.append(res)
            if res["returncode"] != expect_rc:
                raise AssertionError(f"Expected rc={expect_rc}, got {res}")
            if expect_sub is not None and expect_sub not in res["stdout"]:
                raise AssertionError(f"Missing {expect_sub!r} in stdout: {res}")
            return res

        check([str(binary), "--version"], 0, "rustswitch ")
        check([str(binary), "--help"], 0, "Ctrl+Space")
        check([str(binary), "--doctor"], 0, "hook_free=true")
        check([str(binary), "--self-test", "--bookmarks", str(bm_fixture)], 0, "bookmarks=2")

        for src_file in Path("src").rglob("*.rs"):
            text = src_file.read_text(encoding="utf-8")
            assert "WH_KEYBOARD_LL" not in text, f"Forbidden WH_KEYBOARD_LL found in {src_file}"

        report = {
            "status": "PASS",
            "timestamp_utc": datetime.now(timezone.utc).isoformat(),
            "platform": platform.platform(),
            "binary": {"path": str(binary), "size_bytes": binary.stat().st_size},
            "hook_free_verified": True,
            "steps_executed": len(steps),
            "steps": steps,
        }
        report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"PASS: verified {len(steps)} steps, proof saved to {report_path}")
        return 0
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
        if not report_path.exists():
            print("ERROR: proof artifact missing after cleanup", file=sys.stderr)
            return 1


if __name__ == "__main__":
    sys.exit(main())
