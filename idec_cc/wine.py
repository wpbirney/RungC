"""Run the licensed compiler offline, against a disposable copy of the prefix."""

import os
import shutil
import subprocess as sp
import tempfile
from pathlib import Path

from .devices import CompileError
from .project import code, members

ROOT = Path(__file__).resolve().parents[1]
LOCAL = ROOT / ".local"
TOOLS = ROOT / "tools"
WINDLDR = Path("drive_c/Program Files (x86)/IDEC/IDEC Automation Organizer/WindLDR")


def run(project_bytes):
    prefix = LOCAL / "prefix"
    if not (prefix / WINDLDR / "WINDLDR.exe").is_file():
        raise CompileError("WindLDR missing in .local/prefix (see README)")
    with tempfile.TemporaryDirectory(dir=LOCAL) as scratch:
        tmp = Path(scratch)
        clone = tmp / "wine"
        helper = tmp / "driver.exe"
        sp.run(
            ["x86_64-w64-mingw32-gcc", "-O2", "-Wall", "-o", helper, TOOLS / "windldr.c"],
            check=True,
        )
        sp.run(["cp", "-a", "--reflink=auto", prefix, clone], check=True)
        project = clone / "drive_c/build.pjw"
        project.write_bytes(project_bytes)
        display = sp.Popen(
            ["Xvfb", "-displayfd", "1", "-screen", "0", "1280x900x24", "-nolisten", "tcp"],
            stdout=sp.PIPE,
            stderr=sp.DEVNULL,
        )
        env = dict(os.environ, WINEPREFIX=str(clone), WINEDEBUG="-all")
        try:
            number = display.stdout.readline().strip()
            if not number.isdigit():
                raise CompileError("Xvfb did not start")
            env["DISPLAY"] = ":" + number.decode()
            log = tmp / "driver.log"
            with log.open("w") as stream:
                run = sp.run(
                    ["wine", helper],
                    cwd=clone / WINDLDR,
                    env=env,
                    timeout=120,
                    stderr=stream,
                    check=False,
                )
            if run.returncode:
                if os.environ.get("IDEC_DEBUG") and shutil.which("import"):
                    sp.run(
                        ["import", "-window", "root", LOCAL / "failure.png"], env=env, check=False
                    )
                raise CompileError(log.read_text().strip() or "WindLDR failed")
        finally:
            try:
                sp.run(["wineserver", "-k"], env=env, timeout=10, check=False)
            finally:
                display.stdout.close()
                display.terminate()
                display.wait(timeout=10)
        parts = members(project)
        if not parts.get("build.ldr") or any(n.lower().endswith(".sip") for n in parts):
            raise CompileError("missing ladder or unexpected script in project")
        code(parts)
        return project.read_bytes()


def check_conversion(files, program):
    import re
    from itertools import count

    from .native import SUB
    from .native import rung as draw_rung

    code(files)
    if SUB not in files or any(n.lower().endswith(".sip") for n in files):
        raise CompileError("missing subroutine or unexpected script in project")
    # Match the mnemonic record prefix, excluding raw device strings in cells.
    pattern = rb"[\x02-\x10]\0\0\0([A-Z0-9<>=()]+)\x01\0\0\x001\x0a\0\0\0EmptyField"
    edge_ids = count()
    for title, networks in program.items():
        section = files.get(f"Subroutines/{title}.sub", b"")
        actual = [v.decode() for v in re.findall(pattern, section)]
        expected = [line.split()[0] for rung in networks for line in rung.listing()]
        if actual != expected:
            raise CompileError(
                f"WindLDR mnemonic mismatch in {title}\nexpected {expected}\nfound {actual}"
            )

        # Ignore the rung header (compiled offsets and mnemonic cache).
        # Check every drawing record, including wire geometry and operands.
        offset = 0
        for index, network in enumerate(networks, 1):
            expected_rung, _ = draw_rung(network, index, 1, 0, edge_ids)
            cells = expected_rung[23:]
            start = section.find(cells, offset)
            if start < 0:
                raise CompileError(
                    f"WindLDR changed elements in {title}, rung {index}, line {network.line}"
                )
            offset = start + len(cells)


def verify(data, program):
    from io import BytesIO

    check_conversion(members(BytesIO(run(data))), program)
