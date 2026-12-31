"""Tests for register arrays, conversions and typed data blocks."""

import unittest
from io import BytesIO
from itertools import product
from pathlib import Path

from idec_cc.devices import CompileError
from idec_cc.forms import CMP_BLOCKS
from idec_cc.lower import listing, lower
from idec_cc.native import SUB, project
from idec_cc.numeric import MODES
from idec_cc.project import members


def scan(source):
    return lower(source)["0 Subroutine"]


def run_access(networks, registers):
    """Evaluate the small subset used by the guarded load/store tests.

    Model a pair by its first address. Check actual indirect addresses and
    branch conditions independently of the compiler's index calculation.
    """
    memory = {f"D{i}": 17 for i in range(7900, 8000)}
    memory.update(registers, M8125=1)

    def address(v):
        if v.endswith(":P15"):
            return f"D{int(v[1:-4]) + memory['P15']}"
        return v

    def read(v):
        return int(v) if v.isdigit() else memory[address(v)]

    for rung in networks:
        active = True
        for op, *args in rung.tests:
            if op == "+":
                active &= bool(read(args[0]))
            elif op == "LC<":
                active &= read(args[0]) < read(args[1])
            else:
                raise AssertionError(op)
        if not active:
            continue
        op, *args = rung.output
        values = list(map(read, args[:-1]))
        if op in ("MOV", "CVDT"):
            result = values[0]
        elif op == "MUL":
            result = values[0] * values[1]
        elif op == "ADD":
            result = sum(values)
        else:
            raise AssertionError(op)
        memory[address(args[-1])] = result
    return memory


class ArrayTests(unittest.TestCase):
    def test_static_addresses(self):
        text = listing(
            lower("""
        const n=4; float data[n]=D100; word other[n]=D200;
        scan { data[n-1] = float(other[1+1]); other[0]++; }
        """)
        )
        self.assertIn("CVDT WTOF D202 D106", text)
        self.assertIn("INC(W) D200", text)
        self.assertNotIn("P15", text)

    def test_array_ranges(self):
        for source in (
            "word a[0]=D10; scan{D0=1;}",
            "word a[2]=D7899; scan{D0=1;}",
            "long a[3]=D55995; scan{D0=1;}",
            "float a[1]=D8000; scan{D0=1;}",
            "bit a[2]=M10; scan{D0=1;}",
            "word a[2]=D5.1; scan{D0=1;}",
            "word a[2]=D0; word a=D2; scan{D0=1;}",
            "word a[2]=D0; scan{D0=a;}",
            "word a[2]=D0; scan{a[1+1]=0;}",
            "word a[2]=D0; scan{D0=a[-1];}",
            "word a[2]=D0; scan{D0=a[1/(1-1)];}",
            "word a[2]=D0; scan{D0=a[65535+1];}",
            "word a[2]=D0; scan{a[I0]=1;}",
            "word a[2]=D0; scan{a[D7998]=1;}",
            "word a[2]=D0; scan{D0=a[D7998+1];}",
            "word a[2]=D0; long x=D4; scan{a[x]=1;}",
            "word a[2]=D0; scan{MOV(0,a[D2]);}",
            "word a[2]=D0; scan{MOV(0,a[],3);}",
            "word a[2]=D0; scan{MOV(a[1][],D10[],2);}",
            "word a[2]=D0; scan{MUL(1,2,a[1]);}",
            "word a[2]=D0; scan{BMOV(a[1],2,D4);}",
            "word a[2]=D0; scan{SUM(a[1],2,D4);}",
            "word a[2]=D0; scan{NRS(2,0,a[1]);}",
            "float a[2]=D0; scan{NSET(1.5,2.0,a[1]);}",
            "long a[2]=D0; scan{DIV(a[0],2,a[1]);}",
        ):
            with self.subTest(source=source), self.assertRaisesRegex(CompileError, "line 1"):
                lower(source)

    def test_word_index_bounds(self):
        rungs = scan("word a[3]=D10; scan{D2=a[D0]; a[D0]=42;}")
        for i in (0, 1, 2, 3, 65535):
            before = {"D10": 10, "D11": 20, "D12": 30, "D13": 40, "D0": i}
            after = run_access(rungs, before)
            self.assertEqual(after["D2"], (i + 1) * 10 if i < 3 else 0)
            for j in range(4):
                register = f"D{10 + j}"
                self.assertEqual(after[register], 42 if j == i and i < 3 else before[register])

    def test_index_snapshot_and_stride(self):
        source = """long a[3]=D100; word i=D0;
        scan { if (I0) { a[i] += a[D1]; } }"""
        rungs = scan(source)
        self.assertEqual(sum(r.output[0] == "CVDT" for r in rungs), 2)
        for i, j, enable in ((1, 0, 1), (0, 1, 1), (2, 2, 1), (3, 1, 1), (1, 3, 1), (1, 0, 0)):
            before = dict(D100=10, D102=20, D104=30, D106=40, D0=i, D1=j, I0=enable)
            after = run_access(rungs, before)
            for k in range(4):
                v = f"D{100 + 2 * k}"
                expected = before[v]
                if k == i and i < 3 and j < 3 and enable:
                    expected += before[f"D{100 + 2 * j}"]
                self.assertEqual(after[v], expected)
        section = members(BytesIO(project(lower(source))))[SUB]
        self.assertIn(b"D0100:P15", section)
        self.assertIn(b"\x03\x00\x00\x00P15", section)
        self.assertNotIn(b"P0015", section)

    def test_nested_and_computed_index(self):
        rungs = scan("word a[3]=D10; word b[2]=D20; scan{D3=a[b[D0]+1];}")
        result = run_access(rungs, dict(D0=1, D20=0, D21=1, D12=77))
        self.assertEqual(result["D3"], 77)

    def test_casts_and_repeat(self):
        source = """int s[4]=D0; float f[4]=D10; word n=D20; scan {
            n=word(f[3]); CVDT(s[1][], f[], 3); CVDT(D2,D30);
        }"""
        text = listing(lower(source))
        self.assertIn("CVDT FTOW D16 D20", text)
        self.assertIn("CVDT ITOF D1[] D10[] 3", text)
        self.assertIn("CVDT WTOF D2 D30", text)
        self.assertIn("CVDT FTOF", listing(lower("float f=D0; scan{f=float(f);}")))

    def test_cast_literal_expression(self):
        text = listing(lower("scan{D0=word(1.5+2.5); D1=word(-5+10);}"))
        self.assertIn("ADD(F) 1.5 2.5", text)
        self.assertIn("CVDT FTOW", text)
        self.assertIn("ADD(L) -5 10", text)
        self.assertIn("CVDT LTOW", text)

    def test_six_source_block_fits(self):
        program = lower("scan{if(I0 && I1){NSET(1,2,3,4,5,6,D0);}}")
        rungs = program["0 Subroutine"]
        self.assertEqual(rungs[0].output, ("OUT", "M7997"))
        self.assertEqual(rungs[1].tests, (("+", "M7997"),))
        self.assertIn(SUB, members(BytesIO(project(program))))

    def test_invalid_transfers(self):
        for body in (
            "CVDT(s[],f[],4);",
            "CVDT(f[],s[],3);",
            "CVDT(s[],f[],0);",
            "CVDT(s[],f[]);",
            "CVDT(s[0],D55999);",
            "CVDT(s[0],I0);",
            "NRS(0,1,s[0]);",
            "NRS(2,1.5,s[0]);",
            "NSET(1,2,3,4,5,6,7,D10);",
            "NSET(f[0],s[0]);",
            "NSET(-32769,s[0]);",
            "NSET(0,D8000);",
            "CMP_GE(s[0],f[0],M0);",
            "CMP_GT(f[0],1.5,D0);",
            "CMP_LE(s[0],32768,M1);",
        ):
            with self.subTest(body=body), self.assertRaises(CompileError):
                lower("int s[3]=D100; float f[2]=D110; scan{" + body + "}")

    def test_mode_fixtures(self):
        modes = MODES.values()
        conversions = scan(Path("examples/conversions.fc").read_text())
        self.assertEqual(
            {r.mode for r in conversions if r.output[0] == "CVDT"},
            {s + "TO" + d for s, d in product(modes, repeat=2)},
        )
        for name, ops in (("transfers", {"NSET", "NRS"}), ("compare_modes", CMP_BLOCKS)):
            networks = scan(Path(f"examples/{name}.fc").read_text())
            self.assertEqual(
                {(r.output[0], r.mode) for r in networks if r.output[0] in ops},
                set(product(ops, modes)),
            )
