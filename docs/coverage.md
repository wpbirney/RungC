# Instruction coverage

Examples emit 127 of the 181 catalog entries. One working form qualifies. See the [README](../README.md) for limits.

In the operand column, `d` reads a D register, `D` writes one, `s` accepts a D register or a constant, and `k` requires a constant. `b` is an M or Q coil, `m` an M relay, `i` an input, and `t` a timer. See each linked example for the specific operand order.

## Basic instructions (41/42)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `AND` | `I0 && I1` |  | [branches.fc](../examples/branches.fc) |
| `ANDLOD` | `I3 && (M0 \|\| !M1)` |  | [count.fc](../examples/count.fc) |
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
| `END` | Main program boundary only | | |
| `JEND` | `skip_if` |  | [flow.fc](../examples/flow.fc) |
| `JMP` | `skip_if` |  | [flow.fc](../examples/flow.fc) |
| `LOD` | `I0` |  | [blocks.fc](../examples/blocks.fc) |
| `LODN` | `!I0` |  | [count.fc](../examples/count.fc) |
| `MCR` | `master` |  | [flow.fc](../examples/flow.fc) |
| `MCS` | `master` |  | [flow.fc](../examples/flow.fc) |
| `OR` | `I0 \|\| I1` |  | [math.fc](../examples/math.fc) |
| `ORLOD` | `(I0 && I1) \|\| (I2 && I3)` |  | [compare.fc](../examples/compare.fc) |
| `ORN` | `I0 \|\| !I1` |  | [math.fc](../examples/math.fc) |
| `OUT` | `OUT` | b | [branches.fc](../examples/branches.fc) |
| `OUTN` | `OUTN` | b | [native.fc](../examples/native.fc) |
| `RST` | `RST` | b | [logic.fc](../examples/logic.fc) |
| `SET` | `SET` | b | [logic.fc](../examples/logic.fc) |
| `SFR` | `SFR` |  | [shift.fc](../examples/shift.fc) |
| `SFRN` | `SFRN` |  | [shift.fc](../examples/shift.fc) |
| `SOTD` | `falling(I1)` |  | [counters.fc](../examples/counters.fc) |
| `SOTU` | `rising(I1)` |  | [counters.fc](../examples/counters.fc) |
| `TIM` | `TIM` |  | [moves.fc](../examples/moves.fc) |
| `TIMO` | `TIMO` |  | [native.fc](../examples/native.fc) |
| `TMH` | `TMH` |  | [native.fc](../examples/native.fc) |
| `TMHO` | `TMHO` |  | [native.fc](../examples/native.fc) |
| `TML` | `TML` |  | [native.fc](../examples/native.fc) |
| `TMLO` | `TMLO` |  | [native.fc](../examples/native.fc) |
| `TMS` | `TMS` |  | [native.fc](../examples/native.fc) |
| `TMSO` | `TMSO` |  | [native.fc](../examples/native.fc) |

## Advanced instructions (86/139)

| Mnemonic | Source form | Operands | Example |
|---|---|---|---|
| `NOP` | `NOP` |  | [flow.fc](../examples/flow.fc) |
| `MOV` | `MOV` | sD | [count.fc](../examples/count.fc) |
| `MOVN` | `MOVN` | sD | [words.fc](../examples/words.fc) |
| `IMOV` | `IMOV` | ddDd | [moves.fc](../examples/moves.fc) |
| `IMOVN` | `IMOVN` | ddDd | [moves.fc](../examples/moves.fc) |
| `MOVC` | Missing | | |
| `BMOV` | `BMOV` | dkD | [blocks.fc](../examples/blocks.fc) |
| `IBMV` | `IBMV` | mdmd | [moves.fc](../examples/moves.fc) |
| `IBMVN` | `IBMVN` | mdmd | [moves.fc](../examples/moves.fc) |
| `NSET` | Missing | | |
| `NRS` | `NRS` | ksD | [blocks.fc](../examples/blocks.fc) |
| `XCHG` | `XCHG` | DD | [words.fc](../examples/words.fc) |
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
| `LC<` | `D0 < D1` |  | [count.fc](../examples/count.fc) |
| `LC>` | `D0 > D1` |  | [compare.fc](../examples/compare.fc) |
| `LC<=` | `D0 <= D1` |  | [compare.fc](../examples/compare.fc) |
| `LC>=` | `D0 >= D1` |  | [math.fc](../examples/math.fc) |
| `ADD` | `ADD` | ssD | [math.fc](../examples/math.fc) |
| `SUB` | `SUB` | ssD | [words.fc](../examples/words.fc) |
| `MUL` | `MUL` | ssD | [math.fc](../examples/math.fc) |
| `DIV` | `DIV` | ssD | [math.fc](../examples/math.fc) |
| `INC` | `INC` | D | [count.fc](../examples/count.fc) |
| `DEC` | `DEC` | D | [words.fc](../examples/words.fc) |
| `ROOT` | `ROOT` | sD | [words.fc](../examples/words.fc) |
| `SUM` | `SUM` | dkD | [words.fc](../examples/words.fc) |
| `RNDM` | `RNDM` | kkD | [words.fc](../examples/words.fc) |
| `ANDW` | `ANDW` | ssD | [words.fc](../examples/words.fc) |
| `ORW` | `ORW` | ssD | [words.fc](../examples/words.fc) |
| `XORW` | `XORW` | ssD | [words.fc](../examples/words.fc) |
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
| `CVDT` | `CVDT` | dD | [moves.fc](../examples/moves.fc) |
| `DTDV` | `DTDV` | sD | [blocks.fc](../examples/blocks.fc) |
| `DTCB` | `DTCB` | dD | [blocks.fc](../examples/blocks.fc) |
| `SWAP` | `SWAP` | sD | [blocks.fc](../examples/blocks.fc) |
| `WKTIM` | Missing | | |
| `WKTBL` | Missing | | |
| `WEEK` | Missing | | |
| `YEAR` | Missing | | |
| `MSG` | Missing | | |
| `DISP` | Missing | | |
| `DGRD` | Missing | | |
| `LABEL` | No explicit labels | | |
| `LJMP` | Missing | | |
| `LCAL` | `void` |  | [functions.fc](../examples/functions.fc) |
| `LRET` | WindLDR supplies subroutine returns | | |
| `DJNZ` | Missing | | |
| `DI` | `DI` | k | [interrupts.fc](../examples/interrupts.fc) |
| `EI` | `EI` | k | [interrupts.fc](../examples/interrupts.fc) |
| `IOREF` | Missing | | |
| `HSCRF` | Missing | | |
| `FRQRF` | Missing | | |
| `XYFS` | Missing | | |
| `CVXTY` | Missing | | |
| `CVYTX` | Missing | | |
| `AVRG` | `AVRG` | dikDb | [buffers.fc](../examples/buffers.fc) |
| `PULS1` | Missing | | |
| `PULS2` | Missing | | |
| `PULS3` | Missing | | |
| `PULS4` | Missing | | |
| `PWM1` | Missing | | |
| `PWM2` | Missing | | |
| `PWM3` | Missing | | |
| `PWM4` | Missing | | |
| `RAMP1` | Missing | | |
| `RAMP2` | Missing | | |
| `RAMPL` | Missing | | |
| `ZRN1` | Missing | | |
| `ZRN2` | Missing | | |
| `ARAMP1` | Missing | | |
| `ARAMP2` | Missing | | |
| `ABS` | Missing | | |
| `JOG` | Missing | | |
| `PID` | Missing | | |
| `PIDA` | Missing | | |
| `PIDD` | Missing | | |
| `DTML` | `DTML` | ssbD | [time.fc](../examples/time.fc) |
| `DTIM` | `DTIM` | ssbD | [time.fc](../examples/time.fc) |
| `DTMH` | `DTMH` | ssbD | [time.fc](../examples/time.fc) |
| `DTMS` | `DTMS` | ssbD | [time.fc](../examples/time.fc) |
| `TTIM` | `TTIM` | D | [time.fc](../examples/time.fc) |
| `RAD` | `RAD` | dD | [float.fc](../examples/float.fc) |
| `DEG` | `DEG` | dD | [float.fc](../examples/float.fc) |
| `SIN` | `SIN` | dD | [float.fc](../examples/float.fc) |
| `COS` | `COS` | dD | [float.fc](../examples/float.fc) |
| `TAN` | `TAN` | dD | [float.fc](../examples/float.fc) |
| `ASIN` | `ASIN` | dD | [float.fc](../examples/float.fc) |
| `ACOS` | `ACOS` | dD | [float.fc](../examples/float.fc) |
| `ATAN` | `ATAN` | dD | [float.fc](../examples/float.fc) |
| `LOGE` | `LOGE` | dD | [float.fc](../examples/float.fc) |
| `LOG10` | `LOG10` | dD | [float.fc](../examples/float.fc) |
| `EXP` | `EXP` | dD | [float.fc](../examples/float.fc) |
| `POW` | `POW` | ddD | [float.fc](../examples/float.fc) |
| `FIFOF` | `FIFOF` | kkDm | [buffers.fc](../examples/buffers.fc) |
| `FIEX` | `FIEX` | d | [buffers.fc](../examples/buffers.fc) |
| `FOEX` | `FOEX` | D | [buffers.fc](../examples/buffers.fc) |
| `NDSRC` | `NDSRC` | sdkD | [blocks.fc](../examples/blocks.fc) |
| `TADD` | `TADD` | ddD | [time.fc](../examples/time.fc) |
| `TSUB` | `TSUB` | ddD | [time.fc](../examples/time.fc) |
| `HTOS` | `HTOS` | dD | [time.fc](../examples/time.fc) |
| `STOH` | `STOH` | dD | [time.fc](../examples/time.fc) |
| `HOUR` | `HOUR` | kDbD | [time.fc](../examples/time.fc) |
| `DLOG` | Missing | | |
| `TRACE` | Missing | | |
| `SCRPT` | Excluded by design | | |
| `SCALE` | Missing | | |
| `FLWA` | Missing | | |
| `FLWP` | Missing | | |
| `UMACRO` | Missing | | |
| `TXD` | Missing | | |
| `ETXD` | Missing | | |
| `RXD` | Missing | | |
| `ERXD` | Missing | | |
| `PING` | Missing | | |
| `EMAIL` | Missing | | |
| `COMRF` | Missing | | |

