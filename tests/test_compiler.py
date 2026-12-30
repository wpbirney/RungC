"""Offline tests. Run tools/check-builds separately for vendor conversion."""

import gzip
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from io import BytesIO
from pathlib import Path

from idec_cc import catalog
from idec_cc.devices import CompileError, device
from idec_cc.lower import listing, lower
from idec_cc.native import SUB, TEMPLATE, project
from idec_cc.project import code, members
from idec_cc.wine import check_conversion


def scan(body):
    return lower("scan {\n" + body + "\n}")["0 Subroutine"]


def project_scan(rungs):
    return project({"0 Subroutine": rungs})


def preview(rungs):
    return listing({"0 Subroutine": rungs})


class CompilerTests(unittest.TestCase):
    def test_precedence(self):
        program = lower("word n=D2; const k=0x10; scan {n += 2 + 3*k;}")
        self.assertEqual(
            [r.output for r in program["0 Subroutine"]],
            [
                ("MUL", "3", "16", "D7998"),
                ("ADD", "2", "D7998", "D7997"),
                ("ADD", "D2", "D7997", "D2"),
            ],
        )

    def test_true_series_parallel(self):
        simple = scan("M0 = I0 && !I1; M1 = I2 || !I3;")
        self.assertEqual(preview(simple), "LOD I0\nANDN I1\nOUT M0\n\nLOD I2\nORN I3\nOUT M1\n")
        branches = scan("M0 = (I0 && I1) || (!I2 && I3);")
        self.assertIn("ORLOD", preview(branches))
        self.assertIn("ANDLOD", preview(scan("M0 = I0 && (I1 || I2);")))

    def test_guard_snapshot(self):
        r = scan("if (M0) {reset(M0); D2++;} else {D2=0;}")
        self.assertEqual(r[0].output, ("OUT", "M7997"))
        self.assertEqual(r[1].tests, r[2].tests)
        self.assertEqual(r[-1].tests, (("-", "M7997"),))
        self.assertEqual(r[-1].output, ("MOV", "0", "D2"))

    def test_conditional_bit_assignment(self):
        r = scan("if (I0) { M1 = !M1; }")
        self.assertEqual([s.output[0] for s in r], ["OUT", "SET", "RST"])
        self.assertEqual(r[1].tests[0], r[2].tests[0])
        self.assertEqual(r[1].tests[-1][1], r[2].tests[-1][1])

    def test_words(self):
        r = scan("D100 = D0 % 5; D101 = D2 * 3; D8 = D4 << 2;")
        self.assertEqual(r[0].output, ("DIV", "D0", "5", "D7998"))
        self.assertEqual(r[1].output, ("MOV", "D7999", "D100"))
        self.assertEqual(r[2].output[-1], "D7996")
        self.assertEqual(r[-1].output, ("SFTL", "D8", "0", "16", "2"))

    def test_split(self):
        r = scan("D10 = 0; if(I0 && I1 && I2 && I3 && I4) {D10 += 3;}")
        self.assertEqual(r[1].output, ("OUT", "M7997"))
        self.assertEqual(r[-1].output, ("ADD", "D10", "3", "D10"))

    def test_edge_input_is_sampled_independently(self):
        r = scan("M0 = I0 && rising(I1);")
        self.assertEqual(r[0].tests, (("+", "I1"), ("SOTU",)))
        self.assertEqual(r[1].tests, (("+", "I0"), ("+", "M7997")))

    def test_wide_branches_and_columns(self):
        chain = " && ".join(f"I{i}" for i in range(8))
        r = scan(f"M0 = ({chain} || I11) && I10;")
        self.assertEqual(len(r), 2)
        self.assertEqual(r[1].tests, (("+", "M7997"), ("+", "I10")))
        bits = " || ".join(f"M{i // 8}{i % 8}" for i in range(25))
        self.assertEqual(len(scan(f"M40 = {bits};")), 4)

    def test_timer(self):
        for op in catalog.TIMERS:
            prog = lower(f"when (!I0 && I1) {op}(T1023, 65535);")
            self.assertEqual(prog["0 Subroutine"][0].output, (op, "T1023", "65535"))
        self.assertEqual(lower("when (I0) TIM(T2, D5);")["0 Subroutine"][0].output[-1], "D5")

    def test_counter(self):
        r = scan("CNTD(C510, 4294967295, !I0, I1);")
        self.assertEqual(r[0].tests, (("inputs", ("-", "I0"), ("+", "I1")),))
        self.assertEqual(r[0].output, ("CNTD", "C510", "4294967295"))

    def test_errors(self):
        for text in (
            "I0=1;",
            "M8125=0;",
            "M0=D1;",
            "D0=I0;",
            "M1=2;",
            "D1=65536;",
            "D1=2/0;",
            "D1=0x;",
            "D1.16=1;",
            "D1=typo;",
            "T0=1;",
            "D8100=3;",
            "if(I0){ }",
            "D1=0",
            "Q12=1;",
            "I0++;",
            "M0++;",
            "D3 = D0 << 16;",
            "D7999=0;",
            "M7900=0;",
            "if(D1){D2=0;}",
            "TIM(T0, 5); TIM(T0, 6);",
            "CNTD(C511, 1, I0, I1);",
            "CNTD(C0, 1, I0, I1); CNT(C1, 1, I0, I1);",
            "SFTL(D0, 0, 16, 16);",
            "MUL(D0, 3, D7899);",
            "DIV(1, 2, D55999);",
            "FIEX(D10);",
            "BMOV(D10, 10, D7891);",
            "SCRPT(1, D0);",
            "FOO(D1);",
            "SIN(D7899,D0);",
            "DIV(1,0,D0);",
            "RNDM(100,50,D0);",
        ):
            with self.subTest(text=text), self.assertRaisesRegex(CompileError, "line 2"):
                scan(text)

    def test_functions(self):
        parts = lower(Path("examples/functions.fc").read_text())
        self.assertEqual(parts["0 Subroutine"][0].output, ("LCAL", "2"))
        self.assertEqual(parts["2 update"][-1].output, ("LCAL", "1"))
        self.assertIn("Subroutines/1 increment.sub", members(BytesIO(project(parts))))
        with self.assertRaisesRegex(CompileError, "depth"):
            lower("void a(){M1=I0;} void b(){a();} void c(){b();} void d(){c();} scan{d();}")
        for src in ("void loop(){loop();} scan{loop();}", "void I0(){M1=I0;} scan{I0();}"):
            with self.assertRaises(CompileError):
                lower(src)

    def test_addresses(self):
        for n in ["I15", "Q11", "M17497", "T1023", "C511", "D55999.15"]:
            self.assertEqual(str(device(n, "C24")), n)
        for n in ["I8", "I16", "Q12", "Q19", "M19", "M17500", "T1024", "D56000", "I30"]:
            with self.assertRaises(CompileError):
                device(n, "C24")


class ProjectTests(unittest.TestCase):
    def test_rung_record(self):
        data = members(BytesIO(project_scan(scan("M0 = I0;"))))[SUB]
        self.assertEqual(len(data), 321)
        self.assertEqual(struct.unpack_from("<I", data, 132)[0], 1)
        self.assertEqual(struct.unpack_from("<I", data, 159)[0], 11)
        self.assertIn(struct.pack("<I4HI", 1001, 0, 0, 1, 0, 5) + b"I0000", data)
        self.assertIn(struct.pack("<I4HI", 1003, 8, 0, 9, 0, 5) + b"M0000", data)
        self.assertEqual(data[-8:], struct.pack("<II", 1018, 85))

    def test_branch_geometry(self):
        data = members(BytesIO(project_scan(scan("M0 = I0 || I1;"))))[SUB]
        self.assertIn(struct.pack("<I4H", 1035, 1, 0, 1, 1), data)
        self.assertIn(struct.pack("<I4H", 1001, 0, 1, 1, 1), data)
        self.assertEqual(data[-8:], struct.pack("<II", 1018, 153))

    def test_all_examples_and_coverage(self):
        base = members(TEMPLATE)
        self.assertIn(b"FC6A-C24XXXE", base["build.ldr"][:128])
        supported = set()
        for p in Path("examples").glob("*.fc"):
            with self.subTest(name=p.stem):
                networks = lower(p.read_text())
                compiled = project(networks)
                parts = members(BytesIO(compiled))
                self.assertEqual(compiled, project(networks))
                self.assertTrue(base.keys() <= parts.keys())
                self.assertFalse(any(k.endswith((".sip", ".cod", ".cmt")) for k in parts))
                self.assertNotIn(b"SCRPT", parts[SUB])
                self.assertNotEqual(parts[SUB], base[SUB])
                for rung in (r for section in networks.values() for r in section):
                    supported.update(line.split()[0].split("(")[0] for line in rung.listing())
        self.assertEqual(supported, catalog.IMPLEMENTED)
        self.assertTrue(supported <= catalog.ALL)

    def test_bad_archives(self):
        for payload in (b"", b"0,a,,3\nxy", b"1,x,,1\nx\n", b"0,a,,0\n\n1,a,,1\nx\n"):
            with self.assertRaises(CompileError):
                members(BytesIO(gzip.compress(payload)))
        with self.assertRaises(CompileError):
            code({"x.ldr": b"unconverted"})
        with self.assertRaisesRegex(CompileError, "mismatch"):
            check_conversion({SUB: b"no cache", "build.cod": b"x"}, lower("scan{M0=I0;}"))

    def test_build_has_no_external_tool_dependency(self):
        with tempfile.TemporaryDirectory() as root:
            env = dict(os.environ, PATH=root)
            subprocess.run(
                [sys.executable, "idec-cc", "build", "examples/count.fc", "-o", root],
                check=True,
                env=env,
                capture_output=True,
            )
            self.assertIn(SUB, members(Path(root) / "count.pjw"))
