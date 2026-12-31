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
    from xml.etree import ElementTree

    from .native import SUB, comment_field, section_path, tag_names
    from .native import rung as draw_rung

    code(files)
    if SUB not in files or any(n.lower().endswith(".sip") for n in files):
        raise CompileError("missing subroutine or unexpected script in project")
    tags = tag_names(program)
    if tags:
        saved = {el.get("Name"): el.get("Tag") for el in ElementTree.fromstring(files["build.tag"])}
        for key, name in tags.items():
            if saved.get(key) != name:
                raise CompileError(f"WindLDR changed tag {name} at {key}")
    # Match the mnemonic record prefix, excluding raw device strings in cells.
    pattern = rb"[\x02-\x10]\0\0\0([A-Z0-9<>=()]+)\x01\0\0\x001\x0a\0\0\0EmptyField"
    edge_ids = count()
    state_ids = {op: count() for op in ("DISP", "DGRD", "PID")}
    macros = {name.split()[1]: body for name, body in program.items() if name.startswith("macro ")}

    def expanded(networks):
        # Editor macros add executable instructions to the mnemonic cache.
        for network in networks:
            op, *args = network.output
            lines = [line.split()[0] for line in network.listing()]
            if op in ("CWRD", "CWWT"):
                yield from "CMACRO LOD SOTU TXD RXD".split()
                continue
            if op == "UMACRO":
                yield from lines[:-1]
                yield "UMSTART"
                yield from expanded(macros[args[0]])
                yield "UMEND"
                continue
            yield from lines
            moves = {"PULSST": 3, "PWMST": 3, "RAMPST": 8, "ZRNST": 4, "PIDST": 10}
            count = (len(args[0]) + 1) // 2 if op == "MACRO" else moves.get(op, 0)
            yield from ["MOV(W)"] * count
            if op == "PIDST":
                yield from "MOV(I) MOV(I) MOV(W) MOV(I) SET RST RST RST".split()

    for title, networks in program.items():
        section = files.get(section_path(title), b"")
        actual = [v.decode() for v in re.findall(pattern, section)]
        expected = list(expanded(networks))
        # The mnemonic cache stores the motion family. The element check below
        # verifies the selected axis, also for repeated calls of the same family.
        expected = [re.sub(r"^(PULS|PWM|RAMP|ZRN|ARAMP)[1-4]$", r"\1", name) for name in expected]
        if actual != expected:
            raise CompileError(
                f"WindLDR mnemonic mismatch in {title}\nexpected {expected}\nfound {actual}"
            )

        # Ignore the rung header (compiled offsets and mnemonic cache).
        # Check every drawing record, including wire geometry and operands.
        offset = 0
        for index, network in enumerate(networks, 1):
            expected_rung, _ = draw_rung(network, index, 1, 0, edge_ids, state_ids)
            note = comment_field(network.comment)
            cells = expected_rung[len(note) + 19 :]
            start = section.find(cells, offset)
            if start < 0:
                raise CompileError(
                    f"WindLDR changed elements in {title}, rung {index}, line {network.line}"
                )
            if network.comment and note not in section[offset:start]:
                raise CompileError(f"WindLDR changed comment in {title}, rung {index}")
            offset = start + len(cells)


def verify(data, program):
    from io import BytesIO

    check_conversion(members(BytesIO(run(data))), program)
