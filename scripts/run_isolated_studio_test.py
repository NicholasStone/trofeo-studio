#!/usr/bin/env python3
"""Cargo target runner for USB-free synthetic Studio tests; no user Agent directories."""
import os
from pathlib import Path
import subprocess
import shutil
import sys
import tempfile
with tempfile.TemporaryDirectory(prefix='trofeo-rust-isolated-') as tmp:
    (Path(tmp)/'target').mkdir()
    # Driver/JPEG tests use cwd-relative public fixtures; copy only repository
    # fixtures so their historical paths work without using a real user home.
    shutil.copytree(Path(__file__).resolve().parents[1]/'tests/fixtures', Path(tmp)/'tests/fixtures')
    env=dict(os.environ,TROFEO_AGENT_HOME=str(Path(tmp)/'agents'))
    for p in ['KIMI','CODEX','CLAUDE','CURSOR','DSH']: env.pop('TROFEO_'+p+'_SESSIONS',None)
    result=subprocess.run([str(Path(sys.argv[1]).resolve()),*sys.argv[2:]],cwd=tmp,env=env)
    sys.exit(result.returncode)
