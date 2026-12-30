"""Read the gzip member table from WindLDR 9.5 projects. Payloads stay opaque."""

import gzip
import re
import zlib

from .devices import CompileError


def members(path):
    result = {}
    remaining = 64 * 1024 * 1024
    try:
        with gzip.open(path, "rb") as f:
            while header := f.readline(4096):
                match = re.fullmatch(rb"(\d{1,6}),([^,\n]+),,(\d{1,10})\n", header)
                if not match or int(match[1]) != len(result):
                    raise CompileError("unrecognized PJW member header")
                name, size = match[2].decode("utf-8"), int(match[3])
                if name in result or size > remaining or len(result) >= 4096:
                    raise CompileError("duplicate member or oversized PJW")
                remaining -= size
                result[name] = f.read(size)
                if len(result[name]) != size or f.read(1) != b"\n":
                    raise CompileError("truncated PJW member")
    except (EOFError, gzip.BadGzipFile, zlib.error, UnicodeError) as exc:
        raise CompileError(f"invalid project: {exc}") from None
    if not result:
        raise CompileError("empty project")
    return result


def code(files):
    entries = [data for name, data in files.items() if name.lower().endswith(".cod")]
    if len(entries) != 1 or not entries[0]:
        raise CompileError("expected one nonempty .cod in converted project")
    return entries[0]
