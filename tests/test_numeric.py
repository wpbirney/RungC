"""Numeric type checking, register footprints and editable ladder elements."""

import unittest
from io import BytesIO
from pathlib import Path

from idec_cc import catalog
from idec_cc.devices import CompileError
from idec_cc.lower import listing, lower
from idec_cc.native import SUB, project
from idec_cc.numeric import MODES, REPEAT, SUPPORTED
from idec_cc.project import members


def networks(source):
    return lower(source)["0 Subroutine"]


class NumericTests(unittest.TestCase):
    def test_upper_word_first(self):
        rungs = networks("int n=D1; scan{D0=3*16; n=-3*16;}")
        self.assertEqual(rungs[0].output, ("MUL", "3", "16", "D7998"))
        self.assertEqual(rungs[1].output, ("MOV", "D7999", "D0"))
        self.assertEqual(rungs[2].output, ("MUL", "-3", "16", "D7996"))
        self.assertEqual(rungs[3].output, ("MOV", "D7997", "D1"))
        self.assertEqual([r.mode for r in rungs], ["W", "W", "I", "I"])
        self.assertIn("SUB(W) 0 1 D0", listing(lower("scan{D0=-1;}")))

    def test_division_footprints(self):
        for kind, mode in (("long", "L"), ("dword", "D")):
            rungs = networks(f"{kind} n=D20; scan{{n=n/3; n=n%3;}}")
            self.assertEqual(
                [r.output for r in rungs],
                [
                    ("DIV", "D20", "3", "D7996"),
                    ("MOV", "D7996", "D20"),
                    ("DIV", "D20", "3", "D7992"),
                    ("MOV", "D7994", "D20"),
                ],
            )
            self.assertTrue(all(r.mode == mode for r in rungs))
        rungs = networks("float x=D0; scan{x=x/3.5;}")
        self.assertEqual(len(rungs), 1)
        self.assertEqual(rungs[0].output, ("DIV", "D0", "3.5", "D0"))

    def test_constant_context_and_comparisons(self):
        text = listing(
            lower("""long n=D0; float x=D2; scan{
            n=100000+2*50000;
            x=1.75+2;
            M0=!(n >= -2147483648) && x>1.0;
        }""")
        )
        for item in (
            "MUL(L) 2 50000 D7998",
            "ADD(L) 100000 D7998 D0",
            "ADD(F) 1.75 2 D2",
            "LC<(L) D0 -2147483648",
            "LC>(F) D2 1.0",
        ):
            self.assertIn(item, text)

    def test_math_functions(self):
        program = lower("float y=D2; scan{y=sqrt(float(D0)+pow(2.0,3.0)); SIN(y,y);}")
        self.assertEqual(
            [r.output[0] for r in program["0 Subroutine"]],
            ["CVDT", "MOV", "MOV", "POW", "ADD", "ROOT", "SIN"],
        )
        text = listing(program)
        self.assertIn("CVDT WTOF D0 D7998", text)
        self.assertIn("POW(F) D7996 D7994 D7992", text)
        self.assertNotIn("SCRPT", text)

    def test_macro_destination(self):
        program = lower("macro put(word x){MOV(7,x);} scan{put(D2);}")
        self.assertIn("MOV(W) 7 A1", listing(program))
        with self.assertRaises(CompileError):
            lower("macro put(word x){MOV(7,x[],2);} scan{put(D2);}")

    def test_repeat_fields(self):
        # Matches a WindLDR ADD(L) save with S1 and D1 checked.
        program = lower("long a=D10; long b=D30; scan{ADD(a[],7,b[],3);}")
        data = members(BytesIO(project(program)))[SUB]
        self.assertIn(b"D0010\x01\0\0\x007\x05\0\0\0D0030\x01\0\0\x003\x04\x05", data)
        self.assertIn("ADD(L) D10[] 7 D30[] 3", listing(program))
        for call, mask in (
            ("MOV(7,D30[],99)", 2),
            ("ADD(D0,D2[],D4,2)", 2),
            ("ADD(D0[],D2[],D4[],3)", 7),
        ):
            self.assertEqual(networks("scan{" + call + ";}")[0].mask, mask)

    def test_invalid_numeric_forms(self):
        for source in (
            "int x=D0; scan{x=-32769;}",
            "int x=D0; scan{x=32768;}",
            "dword x=D0; scan{x=4294967296;}",
            "long x=D0; scan{x=-2147483649;}",
            "long x=D0; scan{x=1+2147483648;}",
            "float x=D0; scan{x=1.0/0.00;}",
            "float x=D0; scan{x=x%2;}",
            "float x=D0; scan{x=~x;}",
            "float x=D0; scan{x=sin(D2);}",
            "float x=D0; scan{x=float(I0);}",
            "long x=D0; scan{x=D1+2;}",
            "int x=D0; scan{M0=x>D2;}",
            "float x=D0; scan{x++;}",
            "float x=D0; scan{INC(x);}",
            "int x=D0; scan{MOV(D2,x);}",
            "dword x=D0; scan{x=x<<1;}",
            "float x=D0; scan{DIV(x,0.0,x);}",
            "scan{D0=0.5;}",
            "scan{D0=0<<-1;}",
            "float x=D55999; scan{x=0;}",
            "long x=D7899; scan{x=1;}",
            "dword x=D55998; scan{DIV(x,2,x);}",
            "long x=D7894; scan{DIV(x,2,x[],2);}",
            "dword x=D7894; scan{SUM(x,4,x);}",
            "long x=D7894; scan{ADD(x[],2,x,4);}",
            "scan{MOV(D1[],D2);}",
            "scan{MOV(0,D1[],0);}",
            "scan{MOV(0,D1[],100);}",
            "scan{MOV(1[],D1,2);}",
            "scan{XCHG(D0[],D10,2);}",
            "scan{MOV(1,D7899[],2);}",
            "scan{MUL(D0,2,D55997[],2);}",
            "scan{MOV(D55999[],D0,2);}",
        ):
            with self.subTest(source=source), self.assertRaisesRegex(CompileError, "line 1"):
                lower(source)

    def test_example_modes(self):
        outputs, contacts, repeated = set(), set(), set()
        for path in Path("examples").glob("*.fc"):
            for section in lower(path.read_text()).values():
                for rung in section:
                    op = rung.output[0]
                    if op in catalog.WORD:
                        outputs.add((op, rung.mode))
                    if rung.repeat:
                        repeated.add(op)
                    for test in rung.tests:
                        if test[0] in catalog.COMPARE:
                            contacts.add((test[0], test[-1]))
        self.assertEqual(catalog.WORD.keys(), SUPPORTED.keys())
        self.assertEqual(outputs, {(op, m) for op, modes in SUPPORTED.items() for m in modes})
        self.assertEqual(contacts, {(op, m) for op in catalog.COMPARE for m in MODES.values()})
        self.assertEqual(repeated, REPEAT | {"CVDT"})
