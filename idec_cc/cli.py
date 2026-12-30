"""Linux-native compile commands and optional offline verification."""

import argparse
import subprocess
from pathlib import Path

from . import catalog
from .devices import CompileError
from .lower import listing, lower
from .native import project
from .project import code, members


def main():
    parser = argparse.ArgumentParser(description="Compile C-style source to FC6A-C24P1CE ladder.")
    commands = parser.add_subparsers(dest="action", required=True)
    for cmd, text in (
        ("list", "preview the generated ladder mnemonics"),
        ("build", "write an editable WindLDR project using Python only"),
        ("verify", "convert an isolated copy with local WindLDR under Wine"),
    ):
        p = commands.add_parser(cmd, aliases=["compile"] if cmd == "build" else [], help=text)
        p.add_argument("source", type=Path)
        if cmd == "build":
            p.add_argument("-o", "--out", type=Path, default=Path("build"), help="output directory")
    inspect = commands.add_parser("inspect", help="list project members")
    inspect.add_argument("project", type=Path)
    inspect.add_argument("--extract-cod", type=Path)
    commands.add_parser("catalog", help="list implemented and remaining manual mnemonics")
    args = parser.parse_args()
    try:
        if args.action == "catalog":
            supported = catalog.IMPLEMENTED
            print(
                f"{len(supported)} of {len(catalog.ALL)} catalog entries have at least one source form"
            )
            print(" ".join(sorted(supported)))
            print("Remaining (SCRPT excluded by design)")
            print(" ".join(sorted(catalog.ALL - supported - {"SCRPT"})))
            return
        if args.action == "inspect":
            files = members(args.project)
            for name, data in files.items():
                print(f"{len(data):9}  {name}")
            if args.extract_cod:
                binary = code(files)
                with args.extract_cod.open("xb") as f:
                    f.write(binary)
            return

        program = lower(args.source.read_text(encoding="utf-8"))
        if args.action == "list":
            print(listing(program), end="")
            return
        data = project(program)
        if args.action == "verify":
            from .wine import verify

            verify(data, program)
            print(f"{args.source} converted and checked in WindLDR")
            return
        output = args.out / (args.source.stem + ".pjw")
        if output.resolve() == args.source.resolve():
            raise CompileError("output would overwrite the source")
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_bytes(data)
        count = sum(map(len, program.values()))
        print(f"{output} ({count} ladder rungs, {len(program)} subroutines)")
    except (ValueError, OSError, subprocess.SubprocessError) as exc:
        parser.exit(1, f"idec-cc: {exc}\n")
