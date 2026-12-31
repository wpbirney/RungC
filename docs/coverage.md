# Instruction coverage

Examples exercise 186 of 186 explicit C24 ladder entries (178 from the manual catalog and 8 additional editor macros). One converted form qualifies. WindLDR supplies END and LRET. RAMPL is unavailable on the C24P1CE. See the [README](../README.md) for limits.

In the operand column, `d` reads a D register, `D` writes one, `s` accepts a D register or a constant, and `k` requires a constant. `b` is an M or Q coil, `m` an M relay, `i` an input, `q` an output, `p` an I or Q, `r` an I or M, `x` quoted ASCII, and `t` a timer. See each linked example for the specific operand order.

## Basic instructions (41 explicit)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `AND` | `I0 && I1` |  | [branches.fc](../examples/branches.fc) |
| `ANDLOD` | `I3 && (M0 \|\| !M1)` |  | [arrays.fc](../examples/arrays.fc) |
| `ANDN` | `I0 && !I1` |  | [branches.fc](../examples/branches.fc) |
| `BPP` | `when (...) { ... }` |  | [branches.fc](../examples/branches.fc) |
| `BPS` | `when (...) { ... }` |  | [branches.fc](../examples/branches.fc) |
| `BRD` | `when (...) { ... }` |  | [branches.fc](../examples/branches.fc) |
| `CC=` | `CC_EQ` |  | [compare.fc](../examples/compare.fc) |
| `CC>=` | `CC_GE` |  | [compare.fc](../examples/compare.fc) |
| `CDP` | `CDP` |  | [counters.fc](../examples/counters.fc) |
| `CDPD` | `CDPD` |  | [counters.fc](../examples/counters.fc) |
| `CNT` | `CNT` |  | [compare.fc](../examples/compare.fc) |
| `CNTD` | `CNTD` |  | [counters.fc](../examples/counters.fc) |
| `CUD` | `CUD` |  | [counters.fc](../examples/counters.fc) |
| `CUDD` | `CUDD` |  | [counters.fc](../examples/counters.fc) |
| `DC=` | `DC_EQ` |  | [compare.fc](../examples/compare.fc) |
| `DC>=` | `DC_GE` |  | [compare.fc](../examples/compare.fc) |
| `END` | WindLDR appends the program end | | |
| `JEND` | `skip_if` |  | [flow.fc](../examples/flow.fc) |
| `JMP` | `skip_if` |  | [flow.fc](../examples/flow.fc) |
| `LOD` | `I0` |  | [analog.fc](../examples/analog.fc) |
| `LODN` | `!I0` |  | [analog.fc](../examples/analog.fc) |
| `MCR` | `master` |  | [flow.fc](../examples/flow.fc) |
| `MCS` | `master` |  | [flow.fc](../examples/flow.fc) |
| `OR` | `I0 \|\| I1` |  | [math.fc](../examples/math.fc) |
| `ORLOD` | `(I0 && I1) \|\| (I2 && I3)` |  | [compare.fc](../examples/compare.fc) |
| `ORN` | `I0 \|\| !I1` |  | [math.fc](../examples/math.fc) |
| `OUT` | `OUT` | b | [arrays.fc](../examples/arrays.fc) |
| `OUTN` | `OUTN` | b | [native.fc](../examples/native.fc) |
| `RST` | `RST` | b | [decisions.fc](../examples/decisions.fc) |
| `SET` | `SET` | b | [decisions.fc](../examples/decisions.fc) |
| `SFR` | `SFR` |  | [shift.fc](../examples/shift.fc) |
| `SFRN` | `SFRN` |  | [shift.fc](../examples/shift.fc) |
| `SOTD` | `falling(I1)` |  | [counters.fc](../examples/counters.fc) |
| `SOTU` | `rising(I1)` |  | [arrays.fc](../examples/arrays.fc) |
| `TIM` | `TIM` |  | [moves.fc](../examples/moves.fc) |
| `TIMO` | `TIMO` |  | [native.fc](../examples/native.fc) |
| `TMH` | `TMH` |  | [native.fc](../examples/native.fc) |
| `TMHO` | `TMHO` |  | [native.fc](../examples/native.fc) |
| `TML` | `TML` |  | [native.fc](../examples/native.fc) |
| `TMLO` | `TMLO` |  | [native.fc](../examples/native.fc) |
| `TMS` | `TMS` |  | [native.fc](../examples/native.fc) |
| `TMSO` | `TMSO` |  | [native.fc](../examples/native.fc) |

## Advanced instructions (137 explicit)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `NOP` | `NOP` |  | [flow.fc](../examples/flow.fc) |
| `MOV` | `MOV` | sD | [arrays.fc](../examples/arrays.fc) |
| `MOVN` | `MOVN` | sD | [modes.fc](../examples/modes.fc) |
| `IMOV` | `IMOV` | ddDd | [moves.fc](../examples/moves.fc) |
| `IMOVN` | `IMOVN` | ddDd | [moves.fc](../examples/moves.fc) |
| `MOVC` | `MOVC` | xD | [records.fc](../examples/records.fc) |
| `BMOV` | `BMOV` | dkD | [blocks.fc](../examples/blocks.fc) |
| `IBMV` | `IBMV` | mdmd | [moves.fc](../examples/moves.fc) |
| `IBMVN` | `IBMVN` | mdmd | [moves.fc](../examples/moves.fc) |
| `NSET` | `NSET` | s...D | [refresh.fc](../examples/refresh.fc) |
| `NRS` | `NRS` | ksD | [arrays.fc](../examples/arrays.fc) |
| `XCHG` | `XCHG` | DD | [modes.fc](../examples/modes.fc) |
| `TCCST` | `TCCST` | st | [moves.fc](../examples/moves.fc) |
| `CMP=` | `CMP_EQ` | ssb | [compare.fc](../examples/compare.fc) |
| `CMP<>` | `CMP_NE` | ssb | [compare.fc](../examples/compare.fc) |
| `CMP<` | `CMP_LT` | ssb | [compare.fc](../examples/compare.fc) |
| `CMP>` | `CMP_GT` | ssb | [compare.fc](../examples/compare.fc) |
| `CMP<=` | `CMP_LE` | ssb | [compare.fc](../examples/compare.fc) |
| `CMP>=` | `CMP_GE` | ssb | [compare.fc](../examples/compare.fc) |
| `ICMP>=` | `ICMP_GE` | sssb | [buffers.fc](../examples/buffers.fc) |
| `LC=` | `D0 == D1` |  | [compare.fc](../examples/compare.fc) |
| `LC<>` | `D0 != D1` |  | [compare.fc](../examples/compare.fc) |
| `LC<` | `D0 < D1` |  | [arrays.fc](../examples/arrays.fc) |
| `LC>` | `D0 > D1` |  | [arrays.fc](../examples/arrays.fc) |
| `LC<=` | `D0 <= D1` |  | [compare.fc](../examples/compare.fc) |
| `LC>=` | `D0 >= D1` |  | [comments.fc](../examples/comments.fc) |
| `ADD` | `ADD` | ssD | [arrays.fc](../examples/arrays.fc) |
| `SUB` | `SUB` | ssD | [indexed.fc](../examples/indexed.fc) |
| `MUL` | `MUL` | ssD | [arrays.fc](../examples/arrays.fc) |
| `DIV` | `DIV` | ssD | [arrays.fc](../examples/arrays.fc) |
| `INC` | `INC` | D | [comments.fc](../examples/comments.fc) |
| `DEC` | `DEC` | D | [modes.fc](../examples/modes.fc) |
| `ROOT` | `ROOT` | sD | [expressions.fc](../examples/expressions.fc) |
| `SUM` | `SUM` | dkD | [modes.fc](../examples/modes.fc) |
| `RNDM` | `RNDM` | kkD | [words.fc](../examples/words.fc) |
| `ANDW` | `ANDW` | ssD | [modes.fc](../examples/modes.fc) |
| `ORW` | `ORW` | ssD | [modes.fc](../examples/modes.fc) |
| `XORW` | `XORW` | ssD | [modes.fc](../examples/modes.fc) |
| `SFTL` | `SFTL` | Dkkk | [blocks.fc](../examples/blocks.fc) |
| `SFTR` | `SFTR` | Dkkk | [blocks.fc](../examples/blocks.fc) |
| `BCDLS` | `BCDLS` | Dk | [moves.fc](../examples/moves.fc) |
| `WSFT` | `WSFT` | skD | [blocks.fc](../examples/blocks.fc) |
| `ROTL` | `ROTL` | Dk | [moves.fc](../examples/moves.fc) |
| `ROTR` | `ROTR` | Dk | [moves.fc](../examples/moves.fc) |
| `HTOB` | `HTOB` | sD | [words.fc](../examples/words.fc) |
| `BTOH` | `BTOH` | sD | [words.fc](../examples/words.fc) |
| `HTOA` | `HTOA` | dkD | [blocks.fc](../examples/blocks.fc) |
| `ATOH` | `ATOH` | dkD | [blocks.fc](../examples/blocks.fc) |
| `BTOA` | `BTOA` | dkD | [blocks.fc](../examples/blocks.fc) |
| `ATOB` | `ATOB` | dkD | [blocks.fc](../examples/blocks.fc) |
| `ENCO` | `ENCO` | dkD | [blocks.fc](../examples/blocks.fc) |
| `DECO` | `DECO` | dD | [blocks.fc](../examples/blocks.fc) |
| `BCNT` | `BCNT` | dkD | [blocks.fc](../examples/blocks.fc) |
| `ALT` | `ALT` | b | [blocks.fc](../examples/blocks.fc) |
| `CVDT` | `CVDT` | dD | [arrays.fc](../examples/arrays.fc) |
| `DTDV` | `DTDV` | sD | [blocks.fc](../examples/blocks.fc) |
| `DTCB` | `DTCB` | dD | [blocks.fc](../examples/blocks.fc) |
| `SWAP` | `SWAP` | sD | [blocks.fc](../examples/blocks.fc) |
| `WKTIM` | `WKTIM` | dddb | [calendar.fc](../examples/calendar.fc) |
| `WKTBL` | `WKTBL` | ddddd | [calendar.fc](../examples/calendar.fc) |
| `WEEK` | `WEEK` | Dmb | [calendar.fc](../examples/calendar.fc) |
| `YEAR` | `YEAR` | Dmb | [calendar.fc](../examples/calendar.fc) |
| `MSG` | `MSG` | x | [display.fc](../examples/display.fc) |
| `DISP` | `DISP` | db | [refresh.fc](../examples/refresh.fc) |
| `DGRD` | `DGRD` | iqD | [refresh.fc](../examples/refresh.fc) |
| `LABEL` | `LABEL` | k | [labels.fc](../examples/labels.fc) |
| `LJMP` | `LJMP` | k | [labels.fc](../examples/labels.fc) |
| `LCAL` | `void` |  | [functions.fc](../examples/functions.fc) |
| `LRET` | WindLDR supplies subroutine returns | | |
| `DJNZ` | `DJNZ` | Dk | [labels.fc](../examples/labels.fc) |
| `DI` | `DI` | k | [interrupts.fc](../examples/interrupts.fc) |
| `EI` | `EI` | k | [interrupts.fc](../examples/interrupts.fc) |
| `IOREF` | `IOREF` | p | [refresh.fc](../examples/refresh.fc) |
| `HSCRF` | `HSCRF` | k | [refresh.fc](../examples/refresh.fc) |
| `FRQRF` | `FRQRF` | k | [refresh.fc](../examples/refresh.fc) |
| `XYFS` | `XYFS` | kkkkk | [analog.fc](../examples/analog.fc) |
| `CVXTY` | `CVXTY` | ksD | [analog.fc](../examples/analog.fc) |
| `CVYTX` | `CVYTX` | ksD | [analog.fc](../examples/analog.fc) |
| `AVRG` | `AVRG` | dikDb | [buffers.fc](../examples/buffers.fc) |
| `PULS1` | `PULS1` | Drm | [pulse.fc](../examples/pulse.fc) |
| `PULS2` | `PULS2` | Drm | [pulse.fc](../examples/pulse.fc) |
| `PULS3` | `PULS3` | Drm | [pulse.fc](../examples/pulse.fc) |
| `PULS4` | `PULS4` | Drm | [pulse.fc](../examples/pulse.fc) |
| `PWM1` | `PWM1` | Drm | [pulse.fc](../examples/pulse.fc) |
| `PWM2` | `PWM2` | Drm | [pulse.fc](../examples/pulse.fc) |
| `PWM3` | `PWM3` | Drm | [pulse.fc](../examples/pulse.fc) |
| `PWM4` | `PWM4` | Drm | [pulse.fc](../examples/pulse.fc) |
| `RAMP1` | `RAMP1` | Drm | [motion.fc](../examples/motion.fc) |
| `RAMP2` | `RAMP2` | Drm | [motion.fc](../examples/motion.fc) |
| `RAMPL` | Unavailable on FC6A-C24P1CE | | |
| `ZRN1` | `ZRN1` | Drrm | [motion.fc](../examples/motion.fc) |
| `ZRN2` | `ZRN2` | Drrm | [motion.fc](../examples/motion.fc) |
| `ARAMP1` | `ARAMP1` | DrrDm | [motion.fc](../examples/motion.fc) |
| `ARAMP2` | `ARAMP2` | DrrDm | [motion.fc](../examples/motion.fc) |
| `ABS` | `ABS` | s | [motion.fc](../examples/motion.fc) |
| `JOG` | `JOG` | Drrm | [motion.fc](../examples/motion.fc) |
| `PID` | `PID` | DmddD | [process.fc](../examples/process.fc) |
| `PIDA` | `PIDA` | Drm | [process.fc](../examples/process.fc) |
| `PIDD` | `PIDD` | Drmd | [process.fc](../examples/process.fc) |
| `DTML` | `DTML` | ssbD | [time.fc](../examples/time.fc) |
| `DTIM` | `DTIM` | ssbD | [time.fc](../examples/time.fc) |
| `DTMH` | `DTMH` | ssbD | [time.fc](../examples/time.fc) |
| `DTMS` | `DTMS` | ssbD | [time.fc](../examples/time.fc) |
| `TTIM` | `TTIM` | D | [time.fc](../examples/time.fc) |
| `RAD` | `RAD` | dD | [expressions.fc](../examples/expressions.fc) |
| `DEG` | `DEG` | dD | [float.fc](../examples/float.fc) |
| `SIN` | `SIN` | dD | [float.fc](../examples/float.fc) |
| `COS` | `COS` | dD | [expressions.fc](../examples/expressions.fc) |
| `TAN` | `TAN` | dD | [float.fc](../examples/float.fc) |
| `ASIN` | `ASIN` | dD | [float.fc](../examples/float.fc) |
| `ACOS` | `ACOS` | dD | [float.fc](../examples/float.fc) |
| `ATAN` | `ATAN` | dD | [float.fc](../examples/float.fc) |
| `LOGE` | `LOGE` | dD | [float.fc](../examples/float.fc) |
| `LOG10` | `LOG10` | dD | [float.fc](../examples/float.fc) |
| `EXP` | `EXP` | dD | [float.fc](../examples/float.fc) |
| `POW` | `POW` | ddD | [expressions.fc](../examples/expressions.fc) |
| `FIFOF` | `FIFOF` | kkDm | [buffers.fc](../examples/buffers.fc) |
| `FIEX` | `FIEX` | d | [buffers.fc](../examples/buffers.fc) |
| `FOEX` | `FOEX` | D | [buffers.fc](../examples/buffers.fc) |
| `NDSRC` | `NDSRC` | sdkD | [blocks.fc](../examples/blocks.fc) |
| `TADD` | `TADD` | ddD | [time.fc](../examples/time.fc) |
| `TSUB` | `TSUB` | ddD | [time.fc](../examples/time.fc) |
| `HTOS` | `HTOS` | dD | [time.fc](../examples/time.fc) |
| `STOH` | `STOH` | dD | [time.fc](../examples/time.fc) |
| `HOUR` | `HOUR` | kDbD | [time.fc](../examples/time.fc) |
| `DLOG` | `DLOG` | xdmD | [records.fc](../examples/records.fc) |
| `TRACE` | `TRACE` | xdmD | [records.fc](../examples/records.fc) |
| `SCRPT` | `SCRPT` | sD | [external.fc](../examples/external.fc) |
| `SCALE` | `SCALE` | dDrDm | [analog.fc](../examples/analog.fc) |
| `FLWA` | `FLWA` | drrDD | [analog.fc](../examples/analog.fc) |
| `FLWP` | `FLWP` | drrDD | [analog.fc](../examples/analog.fc) |
| `UMACRO` | `macro` |  | [macros.fc](../examples/macros.fc) |
| `TXD` | `TXD` | dmD | [transfer.fc](../examples/transfer.fc) |
| `ETXD` | `ETXD` | dmD | [transfer.fc](../examples/transfer.fc) |
| `RXD` | `RXD` | DmD | [transfer.fc](../examples/transfer.fc) |
| `ERXD` | `ERXD` | DmD | [transfer.fc](../examples/transfer.fc) |
| `PING` | `PING` | dmD | [external.fc](../examples/external.fc) |
| `EMAIL` | `EMAIL` | dmD | [external.fc](../examples/external.fc) |
| `COMRF` | `COMRF` |  | [display.fc](../examples/display.fc) |

## Additional editor macro instructions (8 explicit)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `CWRD` | `CWRD` | mDkmD | [protocol.fc](../examples/protocol.fc) |
| `CWWT` | `CWWT` | mdkmD | [protocol.fc](../examples/protocol.fc) |
| `MACRO` | `MACRO` | xD | [parameters.fc](../examples/parameters.fc) |
| `PIDST` | `PIDST` | DmD | [parameters.fc](../examples/parameters.fc) |
| `PULSST` | `PULSST` | D | [parameters.fc](../examples/parameters.fc) |
| `PWMST` | `PWMST` | D | [parameters.fc](../examples/parameters.fc) |
| `RAMPST` | `RAMPST` | D | [parameters.fc](../examples/parameters.fc) |
| `ZRNST` | `ZRNST` | D | [parameters.fc](../examples/parameters.fc) |

## Numeric operands

The examples cover 126 instruction and type combinations in this table. Each link points to a source using the indicated mode. The final column shows one repeat example per supported block. A dash indicates no coverage in this compiler.

| Instruction | W | I | D | L | F | Repeat |
|---|---|---|---|---|---|---|
| `MOV` | [arrays](../examples/arrays.fc) | [indexed](../examples/indexed.fc) | [indexed](../examples/indexed.fc) | [arrays](../examples/arrays.fc) | [arrays](../examples/arrays.fc) | [arrays](../examples/arrays.fc) |
| `ADD` | [arrays](../examples/arrays.fc) | [modes](../examples/modes.fc) | [indexed](../examples/indexed.fc) | [repeat](../examples/repeat.fc) | [expressions](../examples/expressions.fc) | [repeat](../examples/repeat.fc) |
| `SUB` | [modes](../examples/modes.fc) | [indexed](../examples/indexed.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [typed](../examples/typed.fc) | [modes](../examples/modes.fc) |
| `MUL` | [decisions](../examples/decisions.fc) | [typed](../examples/typed.fc) | [modes](../examples/modes.fc) | [arrays](../examples/arrays.fc) | [arrays](../examples/arrays.fc) | [modes](../examples/modes.fc) |
| `DIV` | [arrays](../examples/arrays.fc) | [typed](../examples/typed.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [expressions](../examples/expressions.fc) | [repeat](../examples/repeat.fc) |
| `SUM` | [words](../examples/words.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [repeat](../examples/repeat.fc) | — |
| `INC` | [comments](../examples/comments.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | — | — |
| `DEC` | [words](../examples/words.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | — | — |
| `MOVN` | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | [modes](../examples/modes.fc) | — | [modes](../examples/modes.fc) |
| `ROOT` | [words](../examples/words.fc) | — | [modes](../examples/modes.fc) | — | [expressions](../examples/expressions.fc) | — |
| `XCHG` | [words](../examples/words.fc) | — | [modes](../examples/modes.fc) | — | — | — |
| `ANDW` | [modes](../examples/modes.fc) | — | [typed](../examples/typed.fc) | — | — | [modes](../examples/modes.fc) |
| `ORW` | [modes](../examples/modes.fc) | — | [modes](../examples/modes.fc) | — | — | [modes](../examples/modes.fc) |
| `XORW` | [modes](../examples/modes.fc) | — | [modes](../examples/modes.fc) | — | — | [modes](../examples/modes.fc) |
| `HTOB` | [words](../examples/words.fc) | — | — | — | — | — |
| `BTOH` | [words](../examples/words.fc) | — | — | — | — | — |
| `RNDM` | [words](../examples/words.fc) | — | — | — | — | — |
| `CMP<` | [compare](../examples/compare.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | — |
| `CMP<=` | [compare](../examples/compare.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | — |
| `CMP<>` | [compare](../examples/compare.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | — |
| `CMP=` | [compare](../examples/compare.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | — |
| `CMP>` | [compare](../examples/compare.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | — |
| `CMP>=` | [compare](../examples/compare.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | [compare_modes](../examples/compare_modes.fc) | — |
| `LC<` | [count](../examples/count.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [arrays](../examples/arrays.fc) | [relations](../examples/relations.fc) | — |
| `LC<=` | [compare](../examples/compare.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [locals](../examples/locals.fc) | — |
| `LC<>` | [compare](../examples/compare.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | — |
| `LC=` | [compare](../examples/compare.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | — |
| `LC>` | [compare](../examples/compare.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [arrays](../examples/arrays.fc) | — |
| `LC>=` | [comments](../examples/comments.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [relations](../examples/relations.fc) | [locals](../examples/locals.fc) | — |
| `NRS` | [blocks](../examples/blocks.fc) | [transfers](../examples/transfers.fc) | [transfers](../examples/transfers.fc) | [transfers](../examples/transfers.fc) | [arrays](../examples/arrays.fc) | — |
| `NSET` | [refresh](../examples/refresh.fc) | [transfers](../examples/transfers.fc) | [transfers](../examples/transfers.fc) | [transfers](../examples/transfers.fc) | [transfers](../examples/transfers.fc) | — |

## CVDT conversions

Rows select the source and columns select the destination. All 25 pairs have examples. See [transfers](../examples/transfers.fc) for repeat operands.

| From / to | W | I | D | L | F |
|---|---|---|---|---|---|
| W | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [arrays](../examples/arrays.fc) | [arrays](../examples/arrays.fc) |
| I | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) |
| D | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) |
| L | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) |
| F | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) | [conversions](../examples/conversions.fc) |
