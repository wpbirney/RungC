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
                ("ADD", "2", "D7999", "D7997"),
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
        self.assertEqual(preview(scan("if (I0) { M1 = !M1; }")), "LOD I0\nANDN M1\nOUT M1\n")
        self.assertEqual(
            preview(scan("if (I4 && I1 && Q4) Q1 = 1;")), "LOD I4\nAND I1\nAND Q4\nOUT Q1\n"
        )
        self.assertEqual(preview(scan("if (I0) Q1 = 0;")), "LODN M8125\nOUT Q1\n")
        self.assertEqual(preview(scan("if (Q4) Q1 = 1; else Q1 = 0;")), "LOD Q4\nOUT Q1\n")

    def test_direct_contacts_and_arguments(self):
        r = scan("if (Q4 && I1) { Q1=1; Q2=1; } else Q3=1;")
        self.assertEqual([s.output for s in r], [("OUT", q) for q in ("Q1", "Q2", "Q3")])
        self.assertIn("LODN Q4\nORN I1", preview(r))
        r = lower("void f(bit run, word n){Q1=run;D1=n;} scan{f(I0,D0);}")["0 Subroutine"]
        self.assertEqual([s.output[0] for s in r], ["OUT", "MOV", "LCAL"])

    def test_coil_choices(self):
        r = scan("if(I0) Q1=I1; else Q1=I2;")
        self.assertEqual([s.output for s in r], [("OUT", "Q1")])
        self.assertIn("ORLOD", preview(r))
        r = scan("switch (D0) { case 1: M1=1; break; default: M1=0; }")
        self.assertEqual(preview(r), "LC=(W) D0 1\nOUT M1\n")

    def test_words(self):
        r = scan("D100 = D0 % 5; D101 = D2 * 3; D8 = D4 << 2;")
        self.assertEqual(r[0].output, ("DIV", "D0", "5", "D7998"))
        self.assertEqual(r[1].output, ("MOV", "D7999", "D100"))
        self.assertEqual(r[2].output[-1], "D7998")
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
            "SCRPT(0, D0);",
            "SCRPT(256, D0);",
            "SCRPT(D1,D7899);",
            "SCRPT(M1,D10);",
            "COMRF(I0);",
            "when (I0) COMRF();",
            "when (I0) LABEL(2);",
            "LABEL(0);",
            "LJMP(9);",
            "LABEL(10); LABEL(10);",
            "DJNZ(D0,256);",
            "PULS1(D7893,M1,M10);",
            "ZRN1(D1,I0,M0,M11);",
            "PIDA(D1,M1,M7890);",
            "PIDD(D100,M0,M10,D130);",
            "PIDD(D100,M0,M10,D99);",
            "ARAMP1(D10,M0,M1,D7890,M10);",
            "RAMPL(D10,M0,M10);",
            "XYFS(30, 1, 2, 3, 4);",
            "XYFS(1, 2, 3, 2, 4);",
            "DISP(D10,Q4);",
            "DGRD(I13,Q0,D1);",
            "NSET(1,2,3,4,D7897);",
            'MOVC("AA", D7899);',
            'MOVC("é", D10);',
            'MSG("1234567890123456789012345");',
            'DLOG("../logs", D0, M0, D10);',
            'TRACE("log", D0, I0, D10);',
            "CWWT(M0, D10, 1, M1, D7899);",
            'MACRO("ABC", D55999);',
            "when (M1) CWRD(M0,D1,2,M3,D10);",
            "FOO(D1);",
            "SIN(D7899,D0);",
            "DIV(1,0,D0);",
            "RNDM(100,50,D0);",
        ):
            with self.subTest(text=text), self.assertRaisesRegex(CompileError, "line 2"):
                scan(text)

    def test_explicit_script_only(self):
        self.assertEqual(scan("SCRPT(1, D0);")[0].output, ("SCRPT", "1", "D0"))
        self.assertEqual(scan("SCRPT(D1, D2);")[0].output, ("SCRPT", "D1", "D2"))
        for path in Path("examples").glob("*.fc"):
            program = lower(path.read_text())
            self.assertEqual(
                sum(r.output[0] == "SCRPT" for body in program.values() for r in body),
                path.read_text().count("SCRPT("),
            )

    def test_target_diagnostics(self):
        with self.assertRaisesRegex(CompileError, "unavailable on the FC6A-C24P1CE"):
            scan("RAMPL(D0,M0,M10);")
        for op in catalog.AUTOMATIC:
            with self.assertRaisesRegex(CompileError, "automatically"):
                scan(op + "();")

    def test_label_scope(self):
        for source in (
            "void f(){LABEL(1);}scan{f();}",
            "void f(){LABEL(2);}scan{LJMP(2);}",
            "void f(){LABEL(2);}scan{LABEL(2);}",
        ):
            with self.assertRaises(CompileError):
                lower(source)
        self.assertFalse(scan("LABEL(42);")[0].tests)
        self.assertFalse(scan("COMRF();")[0].tests)

    def test_macro_scope(self):
        for source in (
            "macro f(word x){LABEL(5);}scan{f(D0);}",
            "macro f(word x){x++;}scan{f(Q0);}",
            "macro f(word x){x++;}scan{x++;}",
            "macro f(word x){x++;}macro g(word y){f(D0);}scan{g(D2);}",
        ):
            with self.assertRaises(CompileError):
                lower(source)
        src = lower(Path("examples/macros.fc").read_text())
        self.assertEqual(src["0 Subroutine"][2].output, ("UMACRO", "1", "D40"))
        self.assertEqual(src["macro 0 advance"][0].output, ("INC", "A1"))
        files = members(BytesIO(project(src)))
        self.assertIn(b"A0001", files["UserDefinedMacros/0.umacro"])
        self.assertIn(b"1 add_offset", files["UserDefinedMacros/1.umacro"])

    def test_strings_are_literal(self):
        net = scan('MOVC("D1",D10); MSG("a // b");')
        sub = members(BytesIO(project_scan(net)))[SUB]
        self.assertIn(struct.pack("<I", 2) + b"D1", sub)
        self.assertIn(b"a // b", sub)
        self.assertIn('MOVC "D1" D10', preview(net))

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

    def test_controller_instances(self):
        statement = "PIDD(D10,M0,M10,D200);"
        program = scan(statement + "PIDD(D300,M0,M60,D500);")
        self.assertEqual([r.instance for r in program], [0, 1])
        data = members(BytesIO(project_scan(program)))[SUB]
        self.assertEqual(data[data.index(b"D0500") + 5 + 4 + 6], 1)
        with self.assertRaisesRegex(CompileError, "32 PIDD"):
            scan(statement * 33)

    def test_profiles(self):
        baseline = members(TEMPLATE)["build.ldr"]
        for statement, profile in (
            ("TXD(D0,M0,D10);", "port"),
            ("ERXD(D0,M0,D10);", "tcp"),
            ("TXD(D0,M0,D10);ERXD(D1,M1,D20);", "both"),
        ):
            ladder = members(BytesIO(project_scan(scan(statement))))["build.ldr"]
            self.assertEqual(ladder, (TEMPLATE.parent / (profile + ".ldr")).read_bytes())
            self.assertNotEqual(ladder, baseline)
        self.assertEqual(members(BytesIO(project_scan(scan("D0++;"))))["build.ldr"], baseline)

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
                self.assertNotEqual(parts[SUB], base[SUB])
                for rung in (r for section in networks.values() for r in section):
                    supported.update(line.split()[0].split("(")[0] for line in rung.listing())
        self.assertEqual(supported, catalog.IMPLEMENTED)
        self.assertEqual(supported, catalog.TARGET - catalog.AUTOMATIC)
        self.assertEqual(catalog.UNAVAILABLE, {"RAMPL"})
        self.assertEqual(catalog.AUTOMATIC, {"END", "LRET"})
        self.assertEqual(len(catalog.MANUAL), 181)
        self.assertEqual(len(supported), 186)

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
