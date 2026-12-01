# Module 11 — Static analysis: read the program before you run it

> **Big idea:** real debuggers rarely make you trace first. They let you
> read the program, then aim.

**You'll be able to:** disassemble an Intcode program without running it ·
explain why that's harder than it looks on a von Neumann machine · build
cross-references and use them to place breakpoints.
**Code:** [`intcode.rs`](../../src/intcode.rs) (`Decoder`, `decode`,
`Display for Instruction`) · [`debug.rs`](../../src/intcode/debug.rs) (`Trace`, `Alignment`) · **Design notes:** D1, D10, D21, D22 · **Intcode:** days 5, 9

---

> **In plain words.** So far, finding interesting addresses meant running
> the program and reading the trace. Real debuggers let you read the program
> first, as a *listing* of instructions with their addresses, and then aim
> your breakpoints. This module shows how to build that listing and what
> makes it tricky on a machine where code and data look alike.

## 1. Intuition

You don't find a recipe step by cooking the whole dish and noting when the
oven goes on. You read the recipe, find "preheat the oven", and put your
bookmark there. So far this debugger has made you cook first: run with
`trace()`, look for the addresses you care about, then add breakpoints. A
*listing* lets you read first.

**Picture it.**

```mermaid
flowchart LR
    img["memory image"] -- "decode_at, one instruction at a time" --> sweep["linear sweep"]
    sweep --> list["listing<br/>address, instruction or data"]
    list -- "who reads and writes each cell" --> xref["cross-references"]
    xref -- "break_on_write 13 becomes 0, 2, 6" --> sess["Session breakpoints"]
    list -- "reject breakpoints on operand cells" --> sess
```

*Figure 11-1. From raw memory to aimed breakpoints, without running the program first.*

<!-- try: program=4,20,1001,20,1,20,1007,20,3,21,1005,21,0,99,0,0,0,0,0,0,0,0; watch=20; label=Read the listing of a loop -->

## 2. Concepts

**How real debuggers aim.** In gdb you write `break parse_input` or
`break main.c:42`. The compiler emitted **debug information** (DWARF on
Linux and macOS) mapping functions and source lines to addresses; gdb
resolves your request to an address, plants the breakpoint, and confirms where
(`info breakpoints`). Intcode has no debug info, so we build the nearest
equivalent ourselves: a listing, cross-references, and our own labels.

**Disassembly.** Turning memory back into instructions with addresses. Two
classic strategies:

- **Linear sweep** (what `objdump -d` does): start at 0, decode, advance by
  the width, repeat; when decoding fails, mark the cell as data and move on
  by one. Simple and complete, but on a von Neumann machine it can mistake
  data for code, and one misread can push it out of step for several
  instructions.
- **Recursive traversal** (what IDA and Ghidra do): start at the entry point
  and follow control flow, including jump targets. It only decodes what can be
  reached, so data stays data, but it needs to know where jumps go, and a jump
  target computed at run time is invisible to it.

**Self-modifying code.** A static listing describes the *initial* image. Day 2
patches operands before running; other programs could rewrite instructions
mid-run. A listing taken at a stop (reading live memory, like gdb's
`x/5i $pc`) is always accurate for that moment.

**Cross-references (xrefs).** From a listing you can compute, for every cell,
which instructions read it and which write it: "`[13]` is written by 0000,
0002 and 0006 and read by 0002, 0006 and 0010". That's exactly what you
worked out by hand when placing breakpoints on day 5. It also gives you
*access breakpoints* for free: "break on every write to 13" resolves to a
list of addresses before the program starts.

**Basic blocks and the control-flow graph (CFG).** Once jumps exist, a
listing splits into *basic blocks*: straight-line runs with one entry and one
exit. Blocks connected by jumps form a CFG, the map compilers and reverse
engineers use to understand loops.

**The one core change (D1's exception).** `Cpu::decode` is private and reads
`self.pc`. But `Decoder` already works over a plain `&[Word]` slice. Lifting
the decode logic into a free function `decode_at(memory: &[Word], pc: usize)`
that `Cpu::decode` calls is a behaviour-preserving refactor, and it gives the
debugger the *same* decoder the CPU uses, so the two can never disagree.
Writing a second decoder in the debugger would avoid touching the core, but
two decoders drift apart; that's the worse trade.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| disassembler / listing | instructions with addresses, from memory | `Display for Instruction` (one at a time) |
| linear sweep | decode sequentially from the start | — |
| recursive traversal | decode by following control flow | — |
| basic block / CFG | straight-line run / graph of blocks | — |
| cross-reference (xref) | who reads or writes an address | — |
| symbol / label | a name for an address | — |
| debug information (DWARF) | compiler tables mapping code to source | none for Intcode |
| access breakpoint | stop before an instruction that touches an address | — |

### Checking decoding while jumps skip code

A listing covers all of memory, but once jumps exist execution only touches
some of it. Day 5's larger example jumps over data at 19–21 and 31–32. Two
run-time checks cover what the listing can't:

- **Raw words beside each trace line** (`Trace`, D21). `1008 21 8 20` must
  read as `EQ [21], #8 -> [20]`: opcode `08`, modes `0, 1, 0`. If the
  mnemonic drops an operand or shows the wrong mode, the words give it away.
- **No instruction may start inside one that already ran** (`Alignment`,
  D22). Add `.stop_on(Alignment::default())` to a session; it pauses if a jump
  lands mid-instruction or the decoder used the wrong width. The test
  `jumps_land_on_instruction_boundaries` runs the larger example for inputs
  7, 8 and 9 under it.

## 4. Code tour

1. **`Decoder::new(memory, pc, modes)`**: it only needs a slice, a pc and the
   mode digits. This is the reusable piece.
2. **`Cpu::decode`**: fetches the first word through `self` and builds the
   `Instruction`. This is what you'll lift into `decode_at`.
3. **`Display for Instruction`, `Src`, `Dst`**: your listing format, already
   written.
4. **`Session::validate`** in `session.rs`: today it can only reject
   out-of-bounds addresses. A listing lets it reject a breakpoint on an
   operand cell too.

## 5. In the real world

- `objdump -d` (linear sweep), IDA Pro and Ghidra (recursive traversal, plus
  xrefs and a CFG view), radare2 / Cutter.
- gdb's `disassemble`, `x/10i $pc` and `layout asm` show live listings around
  the current instruction.
- Malware authors deliberately put data inside code to confuse linear
  sweeps. The same ambiguity exists, innocently, in every Intcode program.

## 6. Exercises

These follow the plan this repo's debugger was designed toward. Do them in
order.

**Build 11.1 — `decode_at`.** Refactor the decode logic into a public free
function and make `Cpu::decode` call it. Every existing test must stay green
without changes: that's the proof it's a pure refactor.

**Build 11.2 — `Listing`.** Implement a linear sweep producing code lines
(`addr`, `Instruction`, width) and data lines (`addr`, word). Render it like
objdump with the raw words: `0002: 1001 13 5 13   ADD  [13], #5 -> [13]`.

**Predict 11.3.** Run your sweep over day 5's example
(`3,13,1001,13,5,13,1002,13,2,13,4,13,99,0`). Which cells become data? Now
run it over your real day 5 input. Find a place where the sweep produces
nonsense, and explain why.

<details><summary>Answer for the example</summary>

Only cell 13 (value 0): opcode `00` doesn't exist, so it's data. Everything
else decodes cleanly because the program stores its single variable after
HALT. Real inputs mix data between code, and that's where a sweep misreads.
</details>

**Build 11.4 — xrefs.** From the listing, build a map from address to
`{ reads: Vec<usize>, writes: Vec<usize> }`. Print the xrefs for cell 13 of
the example and check them against module 08's watch output.

**Build 11.5 — aim, don't trace.** Add `Session::break_on_write(addr)`,
resolved through xrefs before the first instruction, and have the session
print where each breakpoint landed, like `info breakpoints`. Then make
`validate` reject a breakpoint on an operand cell with a helpful message
("7 is operand 1 of 0006: MUL; did you mean 6?").

**Stretch 11.6 — recursive traversal and a CFG.** Once day 5 part 2's jumps
exist, follow jump targets from 0 (immediate targets only), split the
result into basic blocks, and print the CFG in Graphviz `dot` format.

## 7. Check yourself

### Quiz

**1. Which disassembly strategy follows jumps?**

- (a) linear sweep
- (b) recursive traversal
- (c) both
- (d) neither

<details><summary>Answer</summary>

**(b)** Recursive traversal starts at an entry point and follows control
flow. Linear sweep just decodes one instruction after another.
</details>

**2. Why can a linear sweep misread an Intcode program?**

- (a) nothing marks cells as code or data
- (b) Intcode programs are encrypted
- (c) words are too large to decode
- (d) sweeps skip HALT

<details><summary>Answer</summary>

**(a)** On a von Neumann machine a data cell that looks like an opcode gets
decoded as an instruction.
</details>

**3. In day 5's example, `3,13,1001,13,5,13,1002,13,2,13,4,13,99,0`, which address does a sweep mark as data?**

- (a) 0
- (b) 6
- (c) 12
- (d) 13

<details><summary>Answer</summary>

**(d)** Cell 13 holds 0, and opcode `00` doesn't exist. Everything before it
decodes cleanly, ending with HALT at 12.
</details>

**4. Why lift the CPU's own decoder instead of writing a new one for the listing?**

- (a) it runs faster
- (b) one decoder means the listing always matches what the CPU actually does
- (c) Rust forbids two decoders
- (d) it makes the binary smaller

<details><summary>Answer</summary>

**(b)** Two decoders drift apart the first time someone adds an opcode to
only one of them.
</details>

### Think it through

<details><summary>Why is disassembly harder on a von Neumann machine?</summary>

Nothing marks cells as code or data, so the disassembler has to guess. A data
cell that happens to look like an opcode gets decoded as an instruction.
</details>

<details><summary>Why lift the CPU's decoder instead of writing one for the debugger?</summary>

One decoder means the listing always matches what the CPU will actually do.
Two decoders drift apart the first time someone adds an opcode to only one of
them.
</details>

## Key takeaways

- Read first, then aim: a listing plus cross-references replaces "trace, then copy addresses".
- On a von Neumann machine, telling code from data is a guess; recursive traversal guesses better.
- Share one decoder between the CPU and every tool that reads instructions.

## Further reading

- *Practical Binary Analysis*, Dennis Andriesse: chapters on disassembly strategies and their failure modes.
- The DWARF Debugging Standard's introduction (dwarfstd.org): what debug information contains.
