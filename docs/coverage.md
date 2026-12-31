# RungC instruction coverage

Examples exercise 186 of 186 explicit C24 ladder entries (178 from the manual catalog and 8 additional editor macros). One converted form qualifies. WindLDR supplies END and LRET. RAMPL is unavailable on the C24P1CE. See the [RungC reference](language.md) for syntax and limits.

In the operand column, `d` reads a D register, `D` writes one, `s` accepts a D register or a constant, and `k` requires a constant. `b` is an M or Q coil, `m` an M relay, `i` an input, `q` an output, `p` an I or Q, `r` an I or M, `x` quoted ASCII, and `t` a timer. See each linked example for the specific operand order.

## Basic instructions (41 explicit)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `AND` | `I0 && I1` |  | [branches.rc](../examples/branches.rc) |
| `ANDLOD` | `I3 && (M0 \|\| !M1)` |  | [arrays.rc](../examples/arrays.rc) |
| `ANDN` | `I0 && !I1` |  | [branches.rc](../examples/branches.rc) |
| `BPP` | `when (...) { ... }` |  | [branches.rc](../examples/branches.rc) |
| `BPS` | `when (...) { ... }` |  | [branches.rc](../examples/branches.rc) |
| `BRD` | `when (...) { ... }` |  | [branches.rc](../examples/branches.rc) |
| `CC=` | `CC_EQ` |  | [compare.rc](../examples/compare.rc) |
| `CC>=` | `CC_GE` |  | [compare.rc](../examples/compare.rc) |
| `CDP` | `CDP` |  | [counters.rc](../examples/counters.rc) |
| `CDPD` | `CDPD` |  | [counters.rc](../examples/counters.rc) |
| `CNT` | `CNT` |  | [compare.rc](../examples/compare.rc) |
| `CNTD` | `CNTD` |  | [counters.rc](../examples/counters.rc) |
| `CUD` | `CUD` |  | [counters.rc](../examples/counters.rc) |
| `CUDD` | `CUDD` |  | [counters.rc](../examples/counters.rc) |
| `DC=` | `DC_EQ` |  | [compare.rc](../examples/compare.rc) |
| `DC>=` | `DC_GE` |  | [compare.rc](../examples/compare.rc) |
| `END` | WindLDR appends the program end | | |
| `JEND` | `skip_if` |  | [flow.rc](../examples/flow.rc) |
| `JMP` | `skip_if` |  | [flow.rc](../examples/flow.rc) |
| `LOD` | `I0` |  | [analog.rc](../examples/analog.rc) |
| `LODN` | `!I0` |  | [analog.rc](../examples/analog.rc) |
| `MCR` | `master` |  | [flow.rc](../examples/flow.rc) |
| `MCS` | `master` |  | [flow.rc](../examples/flow.rc) |
| `OR` | `I0 \|\| I1` |  | [coils.rc](../examples/coils.rc) |
| `ORLOD` | `(I0 && I1) \|\| (I2 && I3)` |  | [coils.rc](../examples/coils.rc) |
| `ORN` | `I0 \|\| !I1` |  | [math.rc](../examples/math.rc) |
| `OUT` | `OUT` | b | [arrays.rc](../examples/arrays.rc) |
| `OUTN` | `OUTN` | b | [native.rc](../examples/native.rc) |
| `RST` | `RST` | b | [coils.rc](../examples/coils.rc) |
| `SET` | `SET` | b | [coils.rc](../examples/coils.rc) |
| `SFR` | `SFR` |  | [shift.rc](../examples/shift.rc) |
| `SFRN` | `SFRN` |  | [shift.rc](../examples/shift.rc) |
| `SOTD` | `falling(I1)` |  | [counters.rc](../examples/counters.rc) |
| `SOTU` | `rising(I1)` |  | [arrays.rc](../examples/arrays.rc) |
| `TIM` | `TIM` |  | [moves.rc](../examples/moves.rc) |
| `TIMO` | `TIMO` |  | [native.rc](../examples/native.rc) |
| `TMH` | `TMH` |  | [native.rc](../examples/native.rc) |
| `TMHO` | `TMHO` |  | [native.rc](../examples/native.rc) |
| `TML` | `TML` |  | [native.rc](../examples/native.rc) |
| `TMLO` | `TMLO` |  | [native.rc](../examples/native.rc) |
| `TMS` | `TMS` |  | [native.rc](../examples/native.rc) |
| `TMSO` | `TMSO` |  | [native.rc](../examples/native.rc) |

## Advanced instructions (137 explicit)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `NOP` | `NOP` |  | [flow.rc](../examples/flow.rc) |
| `MOV` | `MOV` | sD | [arrays.rc](../examples/arrays.rc) |
| `MOVN` | `MOVN` | sD | [modes.rc](../examples/modes.rc) |
| `IMOV` | `IMOV` | ddDd | [moves.rc](../examples/moves.rc) |
| `IMOVN` | `IMOVN` | ddDd | [moves.rc](../examples/moves.rc) |
| `MOVC` | `MOVC` | xD | [records.rc](../examples/records.rc) |
| `BMOV` | `BMOV` | dkD | [blocks.rc](../examples/blocks.rc) |
| `IBMV` | `IBMV` | mdmd | [moves.rc](../examples/moves.rc) |
| `IBMVN` | `IBMVN` | mdmd | [moves.rc](../examples/moves.rc) |
| `NSET` | `NSET` | s...D | [refresh.rc](../examples/refresh.rc) |
| `NRS` | `NRS` | ksD | [arrays.rc](../examples/arrays.rc) |
| `XCHG` | `XCHG` | DD | [modes.rc](../examples/modes.rc) |
| `TCCST` | `TCCST` | st | [moves.rc](../examples/moves.rc) |
| `CMP=` | `CMP_EQ` | ssb | [compare.rc](../examples/compare.rc) |
| `CMP<>` | `CMP_NE` | ssb | [compare.rc](../examples/compare.rc) |
| `CMP<` | `CMP_LT` | ssb | [compare.rc](../examples/compare.rc) |
| `CMP>` | `CMP_GT` | ssb | [compare.rc](../examples/compare.rc) |
| `CMP<=` | `CMP_LE` | ssb | [compare.rc](../examples/compare.rc) |
| `CMP>=` | `CMP_GE` | ssb | [compare.rc](../examples/compare.rc) |
| `ICMP>=` | `ICMP_GE` | sssb | [buffers.rc](../examples/buffers.rc) |
| `LC=` | `D0 == D1` |  | [coils.rc](../examples/coils.rc) |
| `LC<>` | `D0 != D1` |  | [compare.rc](../examples/compare.rc) |
| `LC<` | `D0 < D1` |  | [arrays.rc](../examples/arrays.rc) |
| `LC>` | `D0 > D1` |  | [arrays.rc](../examples/arrays.rc) |
| `LC<=` | `D0 <= D1` |  | [compare.rc](../examples/compare.rc) |
| `LC>=` | `D0 >= D1` |  | [comments.rc](../examples/comments.rc) |
| `ADD` | `ADD` | ssD | [arrays.rc](../examples/arrays.rc) |
| `SUB` | `SUB` | ssD | [indexed.rc](../examples/indexed.rc) |
| `MUL` | `MUL` | ssD | [arrays.rc](../examples/arrays.rc) |
| `DIV` | `DIV` | ssD | [arrays.rc](../examples/arrays.rc) |
| `INC` | `INC` | D | [comments.rc](../examples/comments.rc) |
| `DEC` | `DEC` | D | [modes.rc](../examples/modes.rc) |
| `ROOT` | `ROOT` | sD | [expressions.rc](../examples/expressions.rc) |
| `SUM` | `SUM` | dkD | [modes.rc](../examples/modes.rc) |
| `RNDM` | `RNDM` | kkD | [words.rc](../examples/words.rc) |
| `ANDW` | `ANDW` | ssD | [modes.rc](../examples/modes.rc) |
| `ORW` | `ORW` | ssD | [modes.rc](../examples/modes.rc) |
| `XORW` | `XORW` | ssD | [modes.rc](../examples/modes.rc) |
| `SFTL` | `SFTL` | Dkkk | [blocks.rc](../examples/blocks.rc) |
| `SFTR` | `SFTR` | Dkkk | [blocks.rc](../examples/blocks.rc) |
| `BCDLS` | `BCDLS` | Dk | [moves.rc](../examples/moves.rc) |
| `WSFT` | `WSFT` | skD | [blocks.rc](../examples/blocks.rc) |
| `ROTL` | `ROTL` | Dk | [moves.rc](../examples/moves.rc) |
| `ROTR` | `ROTR` | Dk | [moves.rc](../examples/moves.rc) |
| `HTOB` | `HTOB` | sD | [words.rc](../examples/words.rc) |
| `BTOH` | `BTOH` | sD | [words.rc](../examples/words.rc) |
| `HTOA` | `HTOA` | dkD | [blocks.rc](../examples/blocks.rc) |
| `ATOH` | `ATOH` | dkD | [blocks.rc](../examples/blocks.rc) |
| `BTOA` | `BTOA` | dkD | [blocks.rc](../examples/blocks.rc) |
| `ATOB` | `ATOB` | dkD | [blocks.rc](../examples/blocks.rc) |
| `ENCO` | `ENCO` | dkD | [blocks.rc](../examples/blocks.rc) |
| `DECO` | `DECO` | dD | [blocks.rc](../examples/blocks.rc) |
| `BCNT` | `BCNT` | dkD | [blocks.rc](../examples/blocks.rc) |
| `ALT` | `ALT` | b | [blocks.rc](../examples/blocks.rc) |
| `CVDT` | `CVDT` | dD | [arrays.rc](../examples/arrays.rc) |
| `DTDV` | `DTDV` | sD | [blocks.rc](../examples/blocks.rc) |
| `DTCB` | `DTCB` | dD | [blocks.rc](../examples/blocks.rc) |
| `SWAP` | `SWAP` | sD | [blocks.rc](../examples/blocks.rc) |
| `WKTIM` | `WKTIM` | dddb | [calendar.rc](../examples/calendar.rc) |
| `WKTBL` | `WKTBL` | ddddd | [calendar.rc](../examples/calendar.rc) |
| `WEEK` | `WEEK` | Dmb | [calendar.rc](../examples/calendar.rc) |
| `YEAR` | `YEAR` | Dmb | [calendar.rc](../examples/calendar.rc) |
| `MSG` | `MSG` | x | [display.rc](../examples/display.rc) |
| `DISP` | `DISP` | db | [refresh.rc](../examples/refresh.rc) |
| `DGRD` | `DGRD` | iqD | [refresh.rc](../examples/refresh.rc) |
| `LABEL` | `LABEL` | k | [labels.rc](../examples/labels.rc) |
| `LJMP` | `LJMP` | k | [labels.rc](../examples/labels.rc) |
| `LCAL` | `void` |  | [functions.rc](../examples/functions.rc) |
| `LRET` | WindLDR supplies subroutine returns | | |
| `DJNZ` | `DJNZ` | Dk | [labels.rc](../examples/labels.rc) |
| `DI` | `DI` | k | [interrupts.rc](../examples/interrupts.rc) |
| `EI` | `EI` | k | [interrupts.rc](../examples/interrupts.rc) |
| `IOREF` | `IOREF` | p | [refresh.rc](../examples/refresh.rc) |
| `HSCRF` | `HSCRF` | k | [refresh.rc](../examples/refresh.rc) |
| `FRQRF` | `FRQRF` | k | [refresh.rc](../examples/refresh.rc) |
| `XYFS` | `XYFS` | kkkkk | [analog.rc](../examples/analog.rc) |
| `CVXTY` | `CVXTY` | ksD | [analog.rc](../examples/analog.rc) |
| `CVYTX` | `CVYTX` | ksD | [analog.rc](../examples/analog.rc) |
| `AVRG` | `AVRG` | dikDb | [buffers.rc](../examples/buffers.rc) |
| `PULS1` | `PULS1` | Drm | [pulse.rc](../examples/pulse.rc) |
| `PULS2` | `PULS2` | Drm | [pulse.rc](../examples/pulse.rc) |
| `PULS3` | `PULS3` | Drm | [pulse.rc](../examples/pulse.rc) |
| `PULS4` | `PULS4` | Drm | [pulse.rc](../examples/pulse.rc) |
| `PWM1` | `PWM1` | Drm | [pulse.rc](../examples/pulse.rc) |
| `PWM2` | `PWM2` | Drm | [pulse.rc](../examples/pulse.rc) |
| `PWM3` | `PWM3` | Drm | [pulse.rc](../examples/pulse.rc) |
| `PWM4` | `PWM4` | Drm | [pulse.rc](../examples/pulse.rc) |
| `RAMP1` | `RAMP1` | Drm | [motion.rc](../examples/motion.rc) |
| `RAMP2` | `RAMP2` | Drm | [motion.rc](../examples/motion.rc) |
| `RAMPL` | Unavailable on FC6A-C24P1CE | | |
| `ZRN1` | `ZRN1` | Drrm | [motion.rc](../examples/motion.rc) |
| `ZRN2` | `ZRN2` | Drrm | [motion.rc](../examples/motion.rc) |
| `ARAMP1` | `ARAMP1` | DrrDm | [motion.rc](../examples/motion.rc) |
| `ARAMP2` | `ARAMP2` | DrrDm | [motion.rc](../examples/motion.rc) |
| `ABS` | `ABS` | s | [motion.rc](../examples/motion.rc) |
| `JOG` | `JOG` | Drrm | [motion.rc](../examples/motion.rc) |
| `PID` | `PID` | DmddD | [process.rc](../examples/process.rc) |
| `PIDA` | `PIDA` | Drm | [process.rc](../examples/process.rc) |
| `PIDD` | `PIDD` | Drmd | [process.rc](../examples/process.rc) |
| `DTML` | `DTML` | ssbD | [time.rc](../examples/time.rc) |
| `DTIM` | `DTIM` | ssbD | [time.rc](../examples/time.rc) |
| `DTMH` | `DTMH` | ssbD | [time.rc](../examples/time.rc) |
| `DTMS` | `DTMS` | ssbD | [time.rc](../examples/time.rc) |
| `TTIM` | `TTIM` | D | [time.rc](../examples/time.rc) |
| `RAD` | `RAD` | dD | [expressions.rc](../examples/expressions.rc) |
| `DEG` | `DEG` | dD | [float.rc](../examples/float.rc) |
| `SIN` | `SIN` | dD | [float.rc](../examples/float.rc) |
| `COS` | `COS` | dD | [expressions.rc](../examples/expressions.rc) |
| `TAN` | `TAN` | dD | [float.rc](../examples/float.rc) |
| `ASIN` | `ASIN` | dD | [float.rc](../examples/float.rc) |
| `ACOS` | `ACOS` | dD | [float.rc](../examples/float.rc) |
| `ATAN` | `ATAN` | dD | [float.rc](../examples/float.rc) |
| `LOGE` | `LOGE` | dD | [float.rc](../examples/float.rc) |
| `LOG10` | `LOG10` | dD | [float.rc](../examples/float.rc) |
| `EXP` | `EXP` | dD | [float.rc](../examples/float.rc) |
| `POW` | `POW` | ddD | [expressions.rc](../examples/expressions.rc) |
| `FIFOF` | `FIFOF` | kkDm | [buffers.rc](../examples/buffers.rc) |
| `FIEX` | `FIEX` | d | [buffers.rc](../examples/buffers.rc) |
| `FOEX` | `FOEX` | D | [buffers.rc](../examples/buffers.rc) |
| `NDSRC` | `NDSRC` | sdkD | [blocks.rc](../examples/blocks.rc) |
| `TADD` | `TADD` | ddD | [time.rc](../examples/time.rc) |
| `TSUB` | `TSUB` | ddD | [time.rc](../examples/time.rc) |
| `HTOS` | `HTOS` | dD | [time.rc](../examples/time.rc) |
| `STOH` | `STOH` | dD | [time.rc](../examples/time.rc) |
| `HOUR` | `HOUR` | kDbD | [time.rc](../examples/time.rc) |
| `DLOG` | `DLOG` | xdmD | [records.rc](../examples/records.rc) |
| `TRACE` | `TRACE` | xdmD | [records.rc](../examples/records.rc) |
| `SCRPT` | `SCRPT` | sD | [external.rc](../examples/external.rc) |
| `SCALE` | `SCALE` | dDrDm | [analog.rc](../examples/analog.rc) |
| `FLWA` | `FLWA` | drrDD | [analog.rc](../examples/analog.rc) |
| `FLWP` | `FLWP` | drrDD | [analog.rc](../examples/analog.rc) |
| `UMACRO` | `macro` |  | [macros.rc](../examples/macros.rc) |
| `TXD` | `TXD` | dmD | [transfer.rc](../examples/transfer.rc) |
| `ETXD` | `ETXD` | dmD | [transfer.rc](../examples/transfer.rc) |
| `RXD` | `RXD` | DmD | [transfer.rc](../examples/transfer.rc) |
| `ERXD` | `ERXD` | DmD | [transfer.rc](../examples/transfer.rc) |
| `PING` | `PING` | dmD | [external.rc](../examples/external.rc) |
| `EMAIL` | `EMAIL` | dmD | [external.rc](../examples/external.rc) |
| `COMRF` | `COMRF` |  | [display.rc](../examples/display.rc) |

## Additional editor macro instructions (8 explicit)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `CWRD` | `CWRD` | mDkmD | [protocol.rc](../examples/protocol.rc) |
| `CWWT` | `CWWT` | mdkmD | [protocol.rc](../examples/protocol.rc) |
| `MACRO` | `MACRO` | xD | [parameters.rc](../examples/parameters.rc) |
| `PIDST` | `PIDST` | DmD | [parameters.rc](../examples/parameters.rc) |
| `PULSST` | `PULSST` | D | [parameters.rc](../examples/parameters.rc) |
| `PWMST` | `PWMST` | D | [parameters.rc](../examples/parameters.rc) |
| `RAMPST` | `RAMPST` | D | [parameters.rc](../examples/parameters.rc) |
| `ZRNST` | `ZRNST` | D | [parameters.rc](../examples/parameters.rc) |

## Numeric operands

The examples cover 126 instruction and type combinations in this table. Each link points to a source using the indicated mode. The final column shows one repeat example per supported block. A dash indicates no coverage in this compiler.

| Instruction | W | I | D | L | F | Repeat |
|---|---|---|---|---|---|---|
| `MOV` | [arrays](../examples/arrays.rc) | [indexed](../examples/indexed.rc) | [indexed](../examples/indexed.rc) | [arrays](../examples/arrays.rc) | [arrays](../examples/arrays.rc) | [arrays](../examples/arrays.rc) |
| `ADD` | [arrays](../examples/arrays.rc) | [modes](../examples/modes.rc) | [indexed](../examples/indexed.rc) | [repeat](../examples/repeat.rc) | [expressions](../examples/expressions.rc) | [repeat](../examples/repeat.rc) |
| `SUB` | [modes](../examples/modes.rc) | [indexed](../examples/indexed.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [typed](../examples/typed.rc) | [modes](../examples/modes.rc) |
| `MUL` | [decisions](../examples/decisions.rc) | [typed](../examples/typed.rc) | [modes](../examples/modes.rc) | [arrays](../examples/arrays.rc) | [arrays](../examples/arrays.rc) | [modes](../examples/modes.rc) |
| `DIV` | [arrays](../examples/arrays.rc) | [typed](../examples/typed.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [expressions](../examples/expressions.rc) | [repeat](../examples/repeat.rc) |
| `SUM` | [words](../examples/words.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [repeat](../examples/repeat.rc) | — |
| `INC` | [comments](../examples/comments.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | — | — |
| `DEC` | [words](../examples/words.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | — | — |
| `MOVN` | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | [modes](../examples/modes.rc) | — | [modes](../examples/modes.rc) |
| `ROOT` | [words](../examples/words.rc) | — | [modes](../examples/modes.rc) | — | [expressions](../examples/expressions.rc) | — |
| `XCHG` | [words](../examples/words.rc) | — | [modes](../examples/modes.rc) | — | — | — |
| `ANDW` | [modes](../examples/modes.rc) | — | [typed](../examples/typed.rc) | — | — | [modes](../examples/modes.rc) |
| `ORW` | [modes](../examples/modes.rc) | — | [modes](../examples/modes.rc) | — | — | [modes](../examples/modes.rc) |
| `XORW` | [modes](../examples/modes.rc) | — | [modes](../examples/modes.rc) | — | — | [modes](../examples/modes.rc) |
| `HTOB` | [words](../examples/words.rc) | — | — | — | — | — |
| `BTOH` | [words](../examples/words.rc) | — | — | — | — | — |
| `RNDM` | [words](../examples/words.rc) | — | — | — | — | — |
| `CMP<` | [compare](../examples/compare.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | — |
| `CMP<=` | [compare](../examples/compare.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | — |
| `CMP<>` | [compare](../examples/compare.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | — |
| `CMP=` | [compare](../examples/compare.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | — |
| `CMP>` | [compare](../examples/compare.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | — |
| `CMP>=` | [compare](../examples/compare.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | [compare_modes](../examples/compare_modes.rc) | — |
| `LC<` | [count](../examples/count.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [arrays](../examples/arrays.rc) | [relations](../examples/relations.rc) | — |
| `LC<=` | [compare](../examples/compare.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [locals](../examples/locals.rc) | — |
| `LC<>` | [compare](../examples/compare.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | — |
| `LC=` | [coils](../examples/coils.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | — |
| `LC>` | [compare](../examples/compare.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [arrays](../examples/arrays.rc) | — |
| `LC>=` | [comments](../examples/comments.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [relations](../examples/relations.rc) | [locals](../examples/locals.rc) | — |
| `NRS` | [blocks](../examples/blocks.rc) | [transfers](../examples/transfers.rc) | [transfers](../examples/transfers.rc) | [transfers](../examples/transfers.rc) | [arrays](../examples/arrays.rc) | — |
| `NSET` | [refresh](../examples/refresh.rc) | [transfers](../examples/transfers.rc) | [transfers](../examples/transfers.rc) | [transfers](../examples/transfers.rc) | [transfers](../examples/transfers.rc) | — |

## CVDT conversions

Rows select the source and columns select the destination. All 25 pairs have examples. See [transfers](../examples/transfers.rc) for repeat operands.

| From / to | W | I | D | L | F |
|---|---|---|---|---|---|
| W | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [arrays](../examples/arrays.rc) | [arrays](../examples/arrays.rc) |
| I | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) |
| D | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) |
| L | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) |
| F | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) | [conversions](../examples/conversions.rc) |
