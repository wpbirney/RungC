"""Mnemonics from IDEC B2342(2) pp. 3-1 through 3-5. COMRF is in A-18."""

from .forms import CONTACT_ID, FORMS

BASIC = """
AND ANDLOD ANDN BPP BPS BRD CC= CC>= CDP CDPD CNT CNTD CUD CUDD DC= DC>=
END JEND JMP LOD LODN MCR MCS OR ORLOD ORN OUT OUTN RST SET SFR SFRN SOTD SOTU
TIM TIMO TMH TMHO TML TMLO TMS TMSO
""".split()
ADVANCED = """
NOP MOV MOVN IMOV IMOVN MOVC BMOV IBMV IBMVN NSET NRS XCHG TCCST
CMP= CMP<> CMP< CMP> CMP<= CMP>= ICMP>= LC= LC<> LC< LC> LC<= LC>=
ADD SUB MUL DIV INC DEC ROOT SUM RNDM ANDW ORW XORW SFTL SFTR BCDLS WSFT ROTL ROTR
HTOB BTOH HTOA ATOH BTOA ATOB ENCO DECO BCNT ALT CVDT DTDV DTCB SWAP
WKTIM WKTBL WEEK YEAR MSG DISP DGRD LABEL LJMP LCAL LRET DJNZ DI EI IOREF HSCRF FRQRF
XYFS CVXTY CVYTX AVRG PULS1 PULS2 PULS3 PULS4 PWM1 PWM2 PWM3 PWM4 RAMP1 RAMP2 RAMPL
ZRN1 ZRN2 ARAMP1 ARAMP2 ABS JOG PID PIDA PIDD DTML DTIM DTMH DTMS TTIM
RAD DEG SIN COS TAN ASIN ACOS ATAN LOGE LOG10 EXP POW FIFOF FIEX FOEX NDSRC
TADD TSUB HTOS STOH HOUR DLOG TRACE SCRPT SCALE FLWA FLWP UMACRO TXD ETXD RXD ERXD
PING EMAIL COMRF
""".split()
# Additional choices under Macro in WindLDR 9.5 for this CPU.
EDITOR = "CWRD CWWT MACRO PIDST PULSST PWMST RAMPST ZRNST".split()
MANUAL = frozenset(BASIC + ADVANCED)
ALL = MANUAL.union(EDITOR)
AUTOMATIC = frozenset({"END", "LRET"})
UNAVAILABLE = frozenset({"RAMPL"})
TARGET = ALL - UNAVAILABLE

TIMERS = frozenset("TIM TIMO TMH TMHO TML TMLO TMS TMSO".split())

# Each of these has a lowering in the project backend. Operand forms are
# deliberately narrower than the controller's full instruction definitions.
COILS = frozenset("OUT OUTN SET RST".split())

# Word forms using zero repeat. The last operand is a writable register.
WORD = {
    op: n
    for n, ops in [
        (1, "INC DEC"),
        (2, "MOV MOVN ROOT HTOB BTOH XCHG"),
        (3, "ADD SUB MUL DIV ANDW ORW XORW RNDM SUM"),
    ]
    for op in ops.split()
}
COMPARE = frozenset("LC= LC<> LC< LC> LC<= LC>=".split())
COUNTERS = frozenset("CNT CDP CUD CNTD CDPD CUDD SFR SFRN".split())
EDGES = {"rising": "SOTU", "falling": "SOTD", "SOTU": "SOTU", "SOTD": "SOTD"}
IMPLEMENTED = (
    FORMS.keys()
    | CONTACT_ID.keys()
    | TIMERS
    | COILS
    | COUNTERS
    | WORD.keys()
    | COMPARE
    | set(EDGES.values())
    | {
        "LCAL",
        "UMACRO",
        "BPS",
        "BRD",
        "BPP",
        "MCS",
        "MCR",
        "JMP",
        "JEND",
        "NOP",
        "LOD",
        "LODN",
        "AND",
        "ANDN",
        "OR",
        "ORN",
        "ANDLOD",
        "ORLOD",
    }
)
