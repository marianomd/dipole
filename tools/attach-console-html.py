#!/usr/bin/env python3
"""Compatibility entry point: attach only matching Console HTML downloads."""
from pathlib import Path
import runpy
import sys

if __name__ == "__main__":
    sys.argv += ["--format", "html"]
    runpy.run_path(str(Path(__file__).with_name("attach-console.py")), run_name="__main__")
