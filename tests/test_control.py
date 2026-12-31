"""Exercise control flow through a small independent model of the emitted rungs."""

import operator
import unittest
from io import BytesIO
from pathlib import Path
from xml.etree import ElementTree

from idec_cc.devices import CompileError
from idec_cc.lower import listing, lower
from idec_cc.native import SUB, project
from idec_cc.project import members

RELATIONS = {
    "LC=": operator.eq,
    "LC<>": operator.ne,
    "LC<": operator.lt,
    "LC<=": operator.le,
    "LC>": operator.gt,
    "LC>=": operator.ge,
}


def execute(source, **initial):
    sections = {int(k.split()[0]): body for k, body in lower(source).items()}
    mem = {"M8125": 1, **initial}

    def value(v):
        return int(v) if v.lstrip("-").isdigit() else mem.get(v, 0)

    def energized(t):
        op, *a = t
        if op in ("+", "-"):
            return bool(value(a[0])) == (op == "+")
        if op == "parallel":
            return any(all(map(energized, path)) for path in a)
        return RELATIONS[op](value(a[0]), value(a[1]))

    def run(number):
        for rung in sections[number]:
            enabled = all(map(energized, rung.tests))
            op, *args = rung.output
            dest = args[-1]
            if op == "OUT":
                mem[dest] = int(enabled)
            elif not enabled:
                continue
            elif op == "LCAL":
                run(int(dest))
            elif op in ("SET", "RST"):
                mem[dest] = int(op == "SET")
            elif op == "MOV":
                mem[dest] = value(args[0])
            elif op in ("ADD", "SUB"):
                mem[dest] = (operator.add if op == "ADD" else operator.sub)(
                    value(args[0]), value(args[1])
                )
            elif op in ("INC", "DEC"):
                mem[dest] = value(dest) + (1 if op == "INC" else -1)
            else:
                raise AssertionError(op)

    run(0)
    return mem


class ControlTests(unittest.TestCase):
    def test_coils_and_latches(self):
        src = """scan {
            if (I0) { Q0=1; M0=I1; D0=9; set(Q1); }
            if (I2) reset(Q1);
        }"""
        for start, run, stop, result in [
            (0, 0, 0, 0),
            (1, 0, 0, 1),
            (0, 1, 0, 1),
            (1, 1, 1, 0),
            (1, 0, 1, 0),
        ]:
            for data in (0, 1):
                m = execute(src, Q0=1, M0=1, D0=3, Q1=start, I0=run, I1=data, I2=stop)
                self.assertEqual(
                    (m["Q0"], m["M0"], m["D0"], m["Q1"]),
                    (run, run and data, 9 if run else 3, result),
                )

    def test_conditional_outputs(self):
        src = """scan {
            if (I0) Q1=I1; else Q1=I2;
            if (I0) Q2=I1; else if (I2) Q2=1; else Q2=0;
            if (I0) { Q3=I1; D0++; } else { Q3=I2; D1++; }
            Q4=1;
            if (I0) Q4=I1;
        }"""
        for select in (0, 1):
            for a in (0, 1):
                for b in (0, 1):
                    m = execute(src, I0=select, I1=a, I2=b, Q1=1, Q2=1, Q3=1)
                    self.assertEqual([m[q] for q in ("Q1", "Q2", "Q3")], [a if select else b] * 3)
                    self.assertEqual(m["Q4"], select and a)

    def test_shared_coil_readback(self):
        src = """scan {
            if (I0) { Q1=I1; Q3=Q1; } else { Q2=Q1; Q1=0; }
            if (I0) { Q4=1; Q4=0; } else Q4=1;
        }"""
        for select in (0, 1):
            for value in (0, 1):
                m = execute(src, I0=select, I1=value, Q1=1)
                self.assertEqual(
                    (m["Q1"], m["Q2"], m["Q3"], m["Q4"]),
                    (select and value, 1 - select, select and value, 1 - select),
                )

    def test_switch_read_after_fallthrough(self):
        src = """scan {
            switch (D0) {
                case 1: Q1=0;
                case 2: Q1=!Q1;
            }
        }"""
        for sel, value, expected in [(1, 1, 1), (2, 1, 0), (2, 0, 1), (3, 1, 0)]:
            self.assertEqual(execute(src, D0=sel, Q1=value)["Q1"], expected)

    def test_switch_output(self):
        src = """scan {
            switch (D0) {
                case 1: Q1=1;
                case 2: Q1=I1; break;
                default: Q1=0;
            }
            switch (D0) {
                case 1: Q2=I1; break;
                case 2: Q2=I1; break;
                default: Q2=0;
            }
        }"""
        for sel in (0, 1, 2, 3):
            for data in (0, 1):
                m = execute(src, D0=sel, I1=data, Q1=1, Q2=1)
                self.assertEqual((m["Q1"], m["Q2"]), (data if sel in (1, 2) else 0,) * 2)

    def test_if_chains_and_nearest_else(self):
        src = """scan {
            if (D0 == 1) { D0 = 2; D1 = 10; }
            else if (D0 == 2) D1 = 20;
            else D1 = 30;
            if (I0) if (I1) D2=1; else D2=2;
        }"""
        for x, y in [(1, 10), (2, 20), (3, 30)]:
            for a, b, z in [(0, 0, 9), (1, 0, 2), (1, 1, 1)]:
                m = execute(src, D0=x, D2=9, I0=a, I1=b)
                self.assertEqual((m["D1"], m["D2"]), (y, z))

    def test_selector_snapshot_fallthrough_and_default(self):
        src = """scan { switch(D0) {
            case 1: D0=3; D1+=10;
            case 2: D1+=20; if(I0) break;
            default: D1+=40; break;
            case 3: { D1+=80; break; }
        }}"""
        for x, stop, total in [(1, 1, 30), (1, 0, 70), (2, 0, 60), (3, 0, 80), (7, 0, 40)]:
            self.assertEqual(execute(src, D0=x, I0=stop)["D1"], total)
        m = execute("int n=D0; scan{switch(n){case -1: case -2: D1++; break;}}", D0=-2)
        self.assertEqual(m["D1"], 1)

    def test_nested_control(self):
        src = Path("examples/nested.fc").read_text()
        self.assertEqual(execute(src, D100=1, D101=0, D102=2, D103=1)["D0"], 43)
        src = Path("examples/loops.fc").read_text()
        m = execute(src, D100=20, D101=0, D102=30, D103=65535, D104=9)
        self.assertEqual((m["D0"], m["D1"]), (50, 2))

    def test_constant_loop(self):
        src = """word data[6]=D10; scan {
            for (word i=0;i<6;i+=2) data[i]=i+1;
            for (int j=5;j>=1;j-=2) data[j]=j;
            for (word k=0;k!=0;k++) D0++;
        }"""
        m = execute(src, D0=99)
        self.assertEqual([m["D" + str(i)] for i in range(10, 16)], [1, 1, 3, 3, 5, 5])
        self.assertEqual(m["D0"], 99)
        self.assertNotIn("LJMP", listing(lower(src)))

    def test_function_arguments_and_locals(self):
        src = Path("examples/parameters_values.fc").read_text()
        for a, b, enable, total, flag in [
            (600, 490, 1, 990, 1),
            (30, 90, 1, 120, 0),
            (600, 500, 0, 0, 0),
        ]:
            m = execute(src, D0=a, D1=b, I0=enable)
            self.assertEqual((m["D2"], m["M0"]), (total, flag))
            self.assertEqual((m["D0"], m["D1"]), (a, b))
        src = """word plus(word a,word b){a+=b;return a;}
        scan{D1=plus(D0,plus(10,11))+plus(1,2);}"""
        m = execute(src, D0=5)
        self.assertEqual((m["D0"], m["D1"]), (5, 29))

    def test_callee_does_not_clobber_caller_guard(self):
        src = """void clear(bit flag){
            if(flag){reset(M0); D0=7;} else {D0=8;}
        }
        scan{if(M0){ clear(I0); D0+=10; } else {D0=90;}}"""
        self.assertEqual(execute(src, M0=1, I0=1)["D0"], 17)
        self.assertEqual(execute(src, M0=1, I0=0)["D0"], 18)
        self.assertEqual(execute(src, M0=0, I0=1)["D0"], 90)

    def test_reuse_and_live_storage_limits(self):
        src = "scan{" + "if(M0){word tmp=D0+1; D0=(tmp+1)+1;}" * 200 + "}"
        self.assertEqual(execute(src, M0=1, D0=0)["D0"], 600)
        locals_ = "".join(f"word temp{i};" for i in range(100))
        with self.assertRaisesRegex(CompileError, "temporaries"):
            lower("scan{" + locals_ + " D0=(D1+D2)+D3;}")
        with self.assertRaisesRegex(CompileError, "locals"):
            lower("scan{" + locals_ + "word extra;}")

    def test_zero_trip_does_not_allocate_timer(self):
        program = lower("scan{for(int i=0;i<0;i++) TIM(T0,10); TIM(T0,20);}")
        self.assertEqual([r.output for r in program["0 Subroutine"]], [("TIM", "T0", "20")])

    def test_diagnostics(self):
        for src in (
            "scan{switch(D0){case 0: break; case 0: break;}}",
            "scan{switch(D0){default: break; default: break;}}",
            "scan{switch(D0){case D1: break;}}",
            "scan{switch(D0){case -1: break;}}",
            "float x=D0;scan{switch(x){case 0: break;}}",
            "scan{break;}",
            "scan{continue;}",
            "scan{switch(D0){case 0:continue;}}",
            "scan{for(word i=0;i<D1;i++) D0++;}",
            "scan{for(word i=0;i<2;i--) D0++;}",
            "scan{for(word i=0;i!=3;i+=2) D0++;}",
            "scan{for(word i=0;i<2;i+=0) D0++;}",
            "scan{for(word i=0;i<2;i++) i++;}",
            "scan{for(word i=0;i<2;i++) D0++;D1=i;}",
            "scan{if(I0){word x=0;}D0=x;}",
            "word f(word x){D0=x;} scan{D1=f(1);}",
            "word f(word x){return x; D0=0;} scan{D1=f(1);}",
            "void f(word x){x++;} scan{f(I0);}",
            "void f(word x){x++;} scan{f();}",
            "void f(word x){x++;} scan{D1=f(1);}",
            "scan{word x=0;NRS(2,1,x);}",
            "scan{word x=D7900;}",
        ):
            with self.subTest(src=src), self.assertRaisesRegex(CompileError, "line"):
                lower(src)


class AnnotationTests(unittest.TestCase):
    def test_comments_preserve_rung_association(self):
        src = """scan {
            // Read channel
            D0 = (D1 + 1) + 2; // complete
            /* Next line
             * A < B & B > C */
            M0 = I0;
            MSG("a // b");
        }"""
        program = lower(src)
        rungs = program["0 Subroutine"]
        self.assertEqual(
            [r.comment for r in rungs],
            ["Read channel\ncomplete", "", "Next line\nA < B & B > C", ""],
        )
        data = members(BytesIO(project(program)))[SUB]
        self.assertIn(b"Read channel\r\ncomplete</KEY>", data)
        self.assertIn(b"A &lt; B &amp; B &gt; C</KEY>", data)

    def test_notes_on_returns_and_else(self):
        src = """word selectValue(word x){
            word temp = 0;
            if(x > 5) temp = 1;
            /* fallback */ else temp = 2;
            return temp; // final value
        }
        scan { D1 = selectValue(D0); }"""
        body = lower(src)["1 selectValue"]
        self.assertEqual(body[-2].comment, "fallback")
        self.assertEqual(body[-1].comment, "final value")

    def test_global_tags_only(self):
        program = lower("""word total=D2; word alias=total; bit active=M10;
            long values[3]=D100; bit ready=I0; bit motor=Q0;
            scan{word scratch=1;total=scratch;}""")
        files = members(BytesIO(project(program)))
        tags = {
            el.get("Name"): el.get("Tag")
            for el in ElementTree.fromstring(files["build.tag"])
            if el.get("Tag")
        }
        self.assertEqual(
            tags,
            {
                "D0002": "total",
                "M0010": "active",
                "D0100": "values",
                "I0000": "ready",
                "Q0000": "motor",
            },
        )
