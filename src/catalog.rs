//! FC6A ladder catalog (B2342(2), ch. 3) and WindLDR 9.5 drawing records.

pub struct Form {
    pub id: u32,
    pub sig: &'static str,
    pub kind: &'static str,
    pub spans: &'static [i64],
    pub option: &'static str,
    pub repeat: bool,
    pub columns: usize,
}

impl Form {
    pub fn width(&self, args: usize) -> usize {
        if self.sig == "s...D" {
            args + 1
        } else if self.columns != 0 {
            self.columns
        } else {
            1 + self.sig.len() + self.repeat as usize
        }
    }
}

// Element ID, operand signature, type, register widths, option, repeat cell, fixed columns.
pub fn form(op: &str) -> Option<Form> {
    let (id, sig, kind, spans, option, repeat, columns): (u32, _, _, &[i64], _, _, _) = match op {
        "CWRD" => (1261, "mDkmD", "", &[1, 1, 1, 1, 6], "", false, 7),
        "CWWT" => (1261, "mdkmD", "", &[1, 1, 1, 1, 6], "", false, 7),
        "MACRO" => (1050, "xD", "", &[], "", false, 4),

        "PULSST" => (1292, "D", "", &[8], "", false, 0),
        "PWMST" => (1291, "D", "", &[8], "", false, 0),
        "RAMPST" => (1293, "D", "", &[12], "", false, 0),
        "ZRNST" => (1294, "D", "", &[14], "", false, 0),
        "PIDST" => (1295, "DmD", "", &[40, 1, 16], "", false, 0),

        "COMRF" => (1315, "", "", &[], "", false, 0),
        "MSG" => (1366, "x", "", &[], "", false, 0),
        "MOVC" => (1382, "xD", "", &[], "", false, 4),

        "PID" => (1310, "DmddD", "I", &[40, 1, 1, 1, 1], "0-4095", false, 0),
        "PIDA" => (1375, "Drm", "", &[40, 1, 1], "", false, 5),
        "PIDD" => (1378, "Drmd", "", &[100, 1, 1, 2], "", false, 7),

        "WKTIM" => (1267, "dddb", "", &[], "0", false, 0),
        "WKTBL" => (1120, "ddddd", "", &[], "", false, 0),
        "WEEK" => (1362, "Dmb", "", &[3, 1, 1], "", false, 5),
        "YEAR" => (1361, "Dmb", "", &[4, 1, 1], "", false, 5),

        "TXD" => (1090, "dmD", "", &[1, 1, 2], "", false, 0),
        "RXD" => (1091, "DmD", "", &[1, 1, 2], "", false, 0),
        "ETXD" => (1355, "dmD", "", &[1, 1, 2], "", false, 0),
        "ERXD" => (1356, "DmD", "", &[1, 1, 2], "", false, 0),
        "DLOG" => (1359, "xdmD", "", &[1, 1, 1, 2], "", false, 4),
        "TRACE" => (1360, "xdmD", "", &[1, 1, 1, 2], "", false, 4),
        "PING" => (1351, "dmD", "", &[2, 1, 2], "", false, 0),
        "EMAIL" => (1352, "dmD", "", &[1, 1, 2], "", false, 0),
        "SCRPT" => (1358, "sD", "", &[1, 2], "", false, 0),

        "LABEL" => (1132, "k", "", &[], "", false, 1),
        "LJMP" => (1129, "k", "", &[], "", false, 0),
        "DJNZ" => (1131, "Dk", "", &[], "", false, 0),
        "NSET" => (1097, "s...D", "W", &[], "", false, 0),
        "DISP" => (1078, "db", "", &[], "BCD4", false, 4),
        "DGRD" => (1079, "iqD", "", &[], "BCD4", false, 0),
        "IOREF" => (1271, "p", "", &[], "", false, 0),
        "HSCRF" => (1309, "k", "", &[], "", false, 1),
        "FRQRF" => (1314, "k", "", &[], "", false, 1),

        "XYFS" => (1134, "kkkkk", "W", &[], "", false, 0),
        "SCALE" => (1368, "dDrDm", "W", &[1, 8, 1, 6, 1], "", false, 0),
        "FLWA" => (1369, "drrDD", "", &[2, 1, 1, 10, 212], "", false, 0),
        "FLWP" => (1370, "drrDD", "D", &[2, 1, 1, 16, 212], "", false, 0),
        "CVXTY" => (1135, "ksD", "W", &[], "", false, 0),
        "CVYTX" => (1136, "ksD", "W", &[], "", false, 0),
        "ABS" => (1371, "s", "", &[2], "1", false, 0),
        "JOG" => (1372, "Drrm", "", &[12, 1, 1, 1], "1", false, 0),
        "DI" => (1284, "k", "", &[], "", false, 0),
        "EI" => (1283, "k", "", &[], "", false, 0),

        "IMOV" => (1054, "ddDd", "W", &[], "", true, 0),
        "IMOVN" => (1055, "ddDd", "W", &[], "", true, 0),
        "IBMV" => (1273, "mdmd", "", &[], "", true, 0),
        "IBMVN" => (1274, "mdmd", "", &[], "", true, 0),
        "ICMP>=" => (1102, "sssb", "W", &[], "", false, 0),
        "TCCST" => (1333, "st", "W", &[], "", true, 0),
        "BCDLS" => (1286, "Dk", "", &[2, 1], "", false, 0),
        "ROTL" => (1071, "Dk", "W", &[], "", false, 0),
        "ROTR" => (1072, "Dk", "W", &[], "", false, 0),

        "CVDT" => (1296, "dD", "W", &[], "", true, 0),
        "AVRG" => (1137, "dikDb", "W", &[1, 1, 1, 3, 1], "", false, 0),
        "FIFOF" => (1340, "kkDm", "W", &[], "0", false, 0),
        "FIEX" => (1341, "d", "W", &[], "0", false, 0),
        "FOEX" => (1342, "D", "W", &[], "0", false, 0),
        "DTDV" => (1117, "sD", "W", &[1, 2], "", false, 0),
        "DTCB" => (1118, "dD", "W", &[2, 1], "", false, 0),
        "ALT" => (1278, "b", "", &[], "", false, 0),
        "ENCO" => (1275, "dkD", "", &[], "", false, 3),
        "DECO" => (1276, "dD", "", &[1, 16], "1", false, 0),

        "DTIM" => (1279, "ssbD", "", &[1, 1, 1, 2], "", false, 0),
        "DTMH" => (1280, "ssbD", "", &[1, 1, 1, 2], "", false, 0),
        "DTMS" => (1281, "ssbD", "", &[1, 1, 1, 2], "", false, 0),
        "DTML" => (1282, "ssbD", "", &[1, 1, 1, 2], "", false, 0),
        "TTIM" => (1285, "D", "", &[3], "", false, 0),

        "NRS" => (1098, "ksD", "W", &[], "", false, 0),
        "BMOV" => (1096, "dkD", "W", &[], "", false, 0),
        "SWAP" => (1319, "sD", "W", &[], "", true, 0),
        "HTOA" => (1113, "dkD", "W", &[], "", false, 0),
        "ATOH" => (1114, "dkD", "W", &[], "", false, 0),
        "BTOA" => (1115, "dkD", "W", &[], "", false, 0),
        "ATOB" => (1116, "dkD", "W", &[], "", false, 0),
        "BCNT" => (1277, "dkD", "", &[], "", false, 0),
        "NDSRC" => (1344, "sdkD", "W", &[], "", false, 0),
        "SFTL" => (1312, "Dkkk", "", &[], "", false, 0),
        "SFTR" => (1313, "Dkkk", "", &[], "", false, 0),
        "WSFT" => (1272, "skD", "", &[], "", false, 0),

        "TADD" => (1345, "ddD", "", &[3, 3, 3], "0", false, 0),
        "TSUB" => (1346, "ddD", "", &[3, 3, 3], "0", false, 0),
        "HOUR" => (1347, "kDbD", "", &[1, 3, 1, 2], "", false, 0),
        "HTOS" => (1349, "dD", "", &[3, 2], "", false, 0),
        "STOH" => (1350, "dD", "", &[2, 3], "", false, 0),
        "POW" => (1308, "ddD", "F", &[2, 2, 2], "", false, 0),

        "PULS1" => (1268, "Drm", "", &[8, 1, 1], "1", false, 0),
        "PWM1" => (1269, "Drm", "", &[8, 1, 1], "1", false, 0),
        "RAMP1" => (1270, "Drm", "", &[12, 1, 1], "1", false, 0),
        "ZRN1" => (1287, "Drrm", "", &[14, 1, 1, 1], "1", false, 0),
        "ARAMP1" => (1363, "DrrDm", "", &[10, 1, 1, 11, 1], "1", false, 0),
        "PULS2" => (1268, "Drm", "", &[8, 1, 1], "2", false, 0),
        "PWM2" => (1269, "Drm", "", &[8, 1, 1], "2", false, 0),
        "RAMP2" => (1270, "Drm", "", &[12, 1, 1], "2", false, 0),
        "ZRN2" => (1287, "Drrm", "", &[14, 1, 1, 1], "2", false, 0),
        "ARAMP2" => (1363, "DrrDm", "", &[10, 1, 1, 11, 1], "2", false, 0),
        "PULS3" => (1268, "Drm", "", &[8, 1, 1], "3", false, 0),
        "PWM3" => (1269, "Drm", "", &[8, 1, 1], "3", false, 0),
        "PULS4" => (1268, "Drm", "", &[8, 1, 1], "4", false, 0),
        "PWM4" => (1269, "Drm", "", &[8, 1, 1], "4", false, 0),

        "RAD" => (1297, "dD", "F", &[2, 2], "", false, 0),
        "DEG" => (1298, "dD", "F", &[2, 2], "", false, 0),
        "SIN" => (1299, "dD", "F", &[2, 2], "", false, 0),
        "COS" => (1300, "dD", "F", &[2, 2], "", false, 0),
        "TAN" => (1301, "dD", "F", &[2, 2], "", false, 0),
        "ASIN" => (1302, "dD", "F", &[2, 2], "", false, 0),
        "ACOS" => (1303, "dD", "F", &[2, 2], "", false, 0),
        "ATAN" => (1304, "dD", "F", &[2, 2], "", false, 0),
        "LOG10" => (1305, "dD", "F", &[2, 2], "", false, 0),
        "EXP" => (1306, "dD", "F", &[2, 2], "", false, 0),
        "LOGE" => (1307, "dD", "F", &[2, 2], "", false, 0),

        "CMP=" => (1334, "ssb", "W", &[], "", true, 0),
        "CMP<>" => (1335, "ssb", "W", &[], "", true, 0),
        "CMP<" => (1336, "ssb", "W", &[], "", true, 0),
        "CMP>" => (1337, "ssb", "W", &[], "", true, 0),
        "CMP<=" => (1338, "ssb", "W", &[], "", true, 0),
        "CMP>=" => (1339, "ssb", "W", &[], "", true, 0),
        _ => return None,
    };
    Some(Form {
        id,
        sig,
        kind,
        spans,
        option,
        repeat,
        columns,
    })
}

pub const BASIC: &[&str] = &[
    "AND", "ANDLOD", "ANDN", "BPP", "BPS", "BRD", "CC=", "CC>=", "CDP", "CDPD", "CNT", "CNTD",
    "CUD", "CUDD", "DC=", "DC>=", "END", "JEND", "JMP", "LOD", "LODN", "MCR", "MCS", "OR", "ORLOD",
    "ORN", "OUT", "OUTN", "RST", "SET", "SFR", "SFRN", "SOTD", "SOTU", "TIM", "TIMO", "TMH",
    "TMHO", "TML", "TMLO", "TMS", "TMSO",
];

pub const ADVANCED: &[&str] = &[
    "NOP", "MOV", "MOVN", "IMOV", "IMOVN", "MOVC", "BMOV", "IBMV", "IBMVN", "NSET", "NRS", "XCHG",
    "TCCST", "CMP=", "CMP<>", "CMP<", "CMP>", "CMP<=", "CMP>=", "ICMP>=", "LC=", "LC<>", "LC<",
    "LC>", "LC<=", "LC>=", "ADD", "SUB", "MUL", "DIV", "INC", "DEC", "ROOT", "SUM", "RNDM", "ANDW",
    "ORW", "XORW", "SFTL", "SFTR", "BCDLS", "WSFT", "ROTL", "ROTR", "HTOB", "BTOH", "HTOA", "ATOH",
    "BTOA", "ATOB", "ENCO", "DECO", "BCNT", "ALT", "CVDT", "DTDV", "DTCB", "SWAP", "WKTIM",
    "WKTBL", "WEEK", "YEAR", "MSG", "DISP", "DGRD", "LABEL", "LJMP", "LCAL", "LRET", "DJNZ", "DI",
    "EI", "IOREF", "HSCRF", "FRQRF", "XYFS", "CVXTY", "CVYTX", "AVRG", "PULS1", "PULS2", "PULS3",
    "PULS4", "PWM1", "PWM2", "PWM3", "PWM4", "RAMP1", "RAMP2", "RAMPL", "ZRN1", "ZRN2", "ARAMP1",
    "ARAMP2", "ABS", "JOG", "PID", "PIDA", "PIDD", "DTML", "DTIM", "DTMH", "DTMS", "TTIM", "RAD",
    "DEG", "SIN", "COS", "TAN", "ASIN", "ACOS", "ATAN", "LOGE", "LOG10", "EXP", "POW", "FIFOF",
    "FIEX", "FOEX", "NDSRC", "TADD", "TSUB", "HTOS", "STOH", "HOUR", "DLOG", "TRACE", "SCRPT",
    "SCALE", "FLWA", "FLWP", "UMACRO", "TXD", "ETXD", "RXD", "ERXD", "PING", "EMAIL", "COMRF",
];

pub const EDITOR: &[&str] = &[
    "CWRD", "CWWT", "MACRO", "PIDST", "PULSST", "PWMST", "RAMPST", "ZRNST",
];

pub const TYPED: &[&str] = &[
    "CMP<", "CMP<=", "CMP<>", "CMP=", "CMP>", "CMP>=", "CVDT", "NRS", "NSET",
];

pub const REPEAT: &[&str] = &[
    "ADD", "ANDW", "DIV", "MOV", "MOVN", "MUL", "ORW", "SUB", "XORW",
];

pub const TIMERS: &[&str] = &["TIM", "TIMO", "TMH", "TMHO", "TML", "TMLO", "TMS", "TMSO"];

pub const COILS: &[&str] = &["OUT", "OUTN", "RST", "SET"];

pub const COUNTERS: &[&str] = &["CDP", "CDPD", "CNT", "CNTD", "CUD", "CUDD", "SFR", "SFRN"];

pub const MODES: &[&str] = &["word", "int", "dword", "long", "float"];

pub const NUMERIC: &[&str] = &[
    "MOV", "ADD", "SUB", "MUL", "DIV", "SUM", "INC", "DEC", "MOVN", "ROOT", "XCHG", "ANDW", "ORW",
    "XORW", "HTOB", "BTOH", "RNDM",
];

pub const COMPARE: &[&str] = &["LC<", "LC<=", "LC<>", "LC=", "LC>", "LC>="];

pub fn element(op: &str) -> u32 {
    match op {
        "SFR" => 1024,
        "SFRN" => 1025,
        "CNT" => 1023,
        "CDP" => 1033,
        "CUD" => 1034,
        "CNTD" => 1324,
        "CDPD" => 1325,
        "CUDD" => 1326,
        "MCS" => 1005,
        "MCR" => 1006,
        "JMP" => 1009,
        "JEND" => 1010,
        "NOP" => 1051,
        "COMRF" => 1315,
        "OUT" => 1003,
        "OUTN" => 1004,
        "SET" => 1007,
        "RST" => 1008,
        "TIM" => 1019,
        "TMH" => 1020,
        "TMS" => 1021,
        "TML" => 1022,
        "TMLO" => 1320,
        "TIMO" => 1321,
        "TMHO" => 1322,
        "TMSO" => 1323,
        "LC=" => 1327,
        "LC<>" => 1328,
        "LC>" => 1329,
        "LC<" => 1330,
        "LC>=" => 1331,
        "LC<=" => 1332,
        "MOV" => 1052,
        "MOVN" => 1053,
        "ADD" => 1062,
        "SUB" => 1063,
        "MUL" => 1064,
        "DIV" => 1065,
        "ANDW" => 1066,
        "ORW" => 1067,
        "XORW" => 1068,
        "XCHG" => 1101,
        "INC" => 1103,
        "DEC" => 1104,
        "ROOT" => 1105,
        "HTOB" => 1111,
        "BTOH" => 1112,
        "RNDM" => 1343,
        "SUM" => 1348,
        "CC=" => 1026,
        "CC>=" => 1027,
        "DC=" => 1092,
        "DC>=" => 1093,
        _ => 0,
    }
}

pub fn arity(op: &str) -> usize {
    match op {
        "INC" => 1,
        "DEC" => 1,
        "MOV" => 2,
        "MOVN" => 2,
        "ROOT" => 2,
        "HTOB" => 2,
        "BTOH" => 2,
        "XCHG" => 2,
        "ADD" => 3,
        "SUB" => 3,
        "MUL" => 3,
        "DIV" => 3,
        "ANDW" => 3,
        "ORW" => 3,
        "XORW" => 3,
        "RNDM" => 3,
        "SUM" => 3,
        _ => 0,
    }
}

pub fn data_type(op: &str) -> u8 {
    match op {
        "" => 0,
        "W" => 1,
        "I" => 2,
        "D" => 3,
        "L" => 4,
        "F" => 5,
        _ => 0,
    }
}

pub fn mode(op: &str) -> &'static str {
    match op {
        "word" => "W",
        "int" => "I",
        "dword" => "D",
        "long" => "L",
        "float" => "F",
        _ => "",
    }
}

pub fn supported(op: &str) -> &'static str {
    match op {
        "MOV" => "WIDLF",
        "ADD" => "WIDLF",
        "SUB" => "WIDLF",
        "MUL" => "WIDLF",
        "DIV" => "WIDLF",
        "SUM" => "WIDLF",
        "INC" => "WIDL",
        "DEC" => "WIDL",
        "MOVN" => "WIDL",
        "ROOT" => "WDF",
        "XCHG" => "WD",
        "ANDW" => "WD",
        "ORW" => "WD",
        "XORW" => "WD",
        "HTOB" => "W",
        "BTOH" => "W",
        "RNDM" => "W",
        _ => "",
    }
}

pub fn alias(op: &str) -> &'static str {
    match op {
        "CMP_EQ" => "CMP=",
        "CMP_NE" => "CMP<>",
        "CMP_LT" => "CMP<",
        "CMP_GT" => "CMP>",
        "CMP_LE" => "CMP<=",
        "CMP_GE" => "CMP>=",
        "ICMP_GE" => "ICMP>=",
        _ => "",
    }
}

pub fn contact(op: &str) -> &'static str {
    match op {
        "CC_EQ" => "CC=",
        "CC_GE" => "CC>=",
        "DC_EQ" => "DC=",
        "DC_GE" => "DC>=",
        _ => "",
    }
}

pub fn edge(op: &str) -> &'static str {
    match op {
        "rising" => "SOTU",
        "falling" => "SOTD",
        "SOTU" => "SOTU",
        "SOTD" => "SOTD",
        _ => "",
    }
}

pub fn math(op: &str) -> &'static str {
    match op {
        "pow" => "POW",
        "rad" => "RAD",
        "deg" => "DEG",
        "sin" => "SIN",
        "cos" => "COS",
        "tan" => "TAN",
        "asin" => "ASIN",
        "acos" => "ACOS",
        "atan" => "ATAN",
        "log10" => "LOG10",
        "exp" => "EXP",
        "loge" => "LOGE",
        "sqrt" => "ROOT",
        _ => "",
    }
}

pub fn initial(op: u32) -> &'static str {
    match op {
        1291 => "0 100 0 100000000 -1 -1",
        1292 => "0 100 0 100000000 -1 -1",
        1293 => "0 100 100 100 0 0 100000000 -1 -1",
        1294 => "0 100 0 100 -1",
        1295 => {
            "0 0 32767 -32768 1 1 1 100 99 1 1 4095 0 100 0 100 10000 \
             500 4095 100 1 0 0 0 0 0 1 0 0"
        }
        1368 => "0 100 0 100.0 0.0 0.0",
        1268 => "0 0 100 100000000 -1 -1",
        1269 => "100 500 0 100000000 -1 -1 0",
        1270 => "0 100 100 100 0 0 100000000 -1 -1 0 0",
        1287 => "0 100 100 -1 100 100 100 0 0 0 0",
        _ => "",
    }
}

pub fn precedence(op: &str) -> u8 {
    match op {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" => 6,
        "!=" => 6,
        "<" => 7,
        "<=" => 7,
        ">" => 7,
        ">=" => 7,
        "<<" => 8,
        ">>" => 8,
        "+" => 9,
        "-" => 9,
        "*" => 10,
        "/" => 10,
        "%" => 10,
        _ => 0,
    }
}

// Fixed settings from the WindLDR Settings tab. PIDD instance IDs go at offset six.
pub fn settings(op: &str) -> &'static [u8] {
    match op {
        "WEEK" => &[
            1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 80, 49, 1, 0, 0, 0, 6, 0, 0, 0,
            77, 111, 110, 100, 97, 121, 12, 0, 0, 0, 51, 50, 52, 48, 48, 48, 48, 48, 48, 48, 48,
            48, 1, 0, 0, 0, 6, 0, 0, 0, 77, 111, 110, 100, 97, 121, 12, 0, 0, 0, 54, 49, 50, 48,
            48, 48, 48, 48, 48, 48, 48, 48,
        ],
        "YEAR" => &[
            1, 0, 0, 0, 1, 0, 1, 0, 1, 208, 7, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0,
            0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 51, 8, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0,
            0, 1, 0, 0, 0,
        ],
        "PIDA" => &[
            0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 255, 127, 0, 0, 0, 128,
            255, 255, 255, 127, 0, 0, 0, 128, 255, 255, 184, 30, 133, 235, 81, 184, 190, 63, 0, 0,
            0, 0, 232, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            144, 1, 0, 0, 0, 0, 0, 0, 0, 0, 36, 64, 0, 0, 0, 0, 0, 0, 52, 64, 0, 0, 0, 0, 0, 0, 20,
            64, 20, 50, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 255, 127, 0,
            0, 0, 128, 255, 255, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0,
        ],
        "PIDD" => &[
            0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 89, 64, 0, 0, 0,
            0, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0, 0, 0, 0, 0, 73, 64, 0, 0, 0, 0, 0, 0, 89, 64, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 89, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            240, 63, 0, 0, 0, 0, 0, 0, 240, 63, 241, 104, 227, 136, 181, 248, 228, 62, 1, 0, 0, 0,
            1, 0, 0, 0, 123, 20, 174, 71, 225, 122, 180, 191, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255,
            255, 255, 255, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        _ => &[],
    }
}
