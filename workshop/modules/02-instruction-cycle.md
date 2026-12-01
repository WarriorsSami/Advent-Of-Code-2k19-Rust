# Module 02 — The instruction cycle

> **Big idea:** fetch, decode, execute, repeat. Decoding is where numbers
> become meaning.

**You'll be able to:** decode an Intcode instruction by hand · explain why
the code has a separate `Instruction` type · add new opcodes without touching
the debugger.
**Code:** [`intcode.rs`](../../src/intcode.rs) (`OpCode`, `ParamMode`, `Src`, `Dst`,
`Instruction`, `Decoder`, `decode`, `execute`, `step`) · **Intcode:** days 2, 5

---

> **In plain words.** Every instruction is handled in three moves. *Fetch*:
> read the number at the pointer. *Decode*: work out which operation it is
> and what its inputs are. *Execute*: do it and move the pointer. Keeping
> decode separate from execute gives you a readable version of each
> instruction that printing, tests and the debugger can all share.

## 1. Intuition

Reading an instruction is like reading a recipe line: "**whisk** *2 eggs*
with *the milk*, into *the bowl*". First you recognise the verb (opcode), then
you collect the ingredients (operands), noting for each whether it's a literal
quantity ("2 eggs": *immediate*) or a reference to something on the counter
("the milk": *position*). Only once the whole line is understood do you start
cooking. Decode first, execute second.

**Picture it.**

```mermaid
flowchart LR
    F["fetch<br/>word at pc"] --> D["decode<br/>opcode + modes → Instruction, width"]
    D -- "bad word" --> X(["CpuError"])
    D --> H{"debugger hook<br/>before_exec"}
    H -- "Continue" --> E["execute<br/>do it, move pc"]
    H -- "Break" --> P(["Paused"])
    E -- "Running or Output" --> F
    E -- "NeedsInput or Halted" --> S(["run_with returns"])
```

*Figure 02-1. One trip around the loop per instruction. Only `execute` changes the machine; decode only reads.*

<!-- try: program=102,3,5,5,99,7; label=Decode 102,3,5,5,99,7 step by step -->

## 2. Concepts

**The cycle.** *Fetch* the word at `pc`. *Decode* it into an operation and
operands, reading as many extra words as the operation needs. *Execute* the
operation, which includes moving `pc`. Every CPU, from a 6502 to a modern
x86, runs this loop; real ones overlap the stages (*pipelining*), emulators
usually don't.

**Intcode's encoding.** The first word packs everything into decimal digits:

```text
   1002  →  0 1 | 0 2
            │ │   └─┴─ opcode 02 = MUL           (word % 100)
            │ └─────── mode of parameter 1 = 0   (position)
            └───────── mode of parameter 2 = 1   (immediate)
                       mode of parameter 3 = 0   (missing digits are 0)
```

Mode digits are read right to left, one per parameter. That's exactly what
`Decoder::next_raw` does with `self.modes % 10` then `self.modes /= 10`.

**A decoded form (IR).** The code doesn't execute raw words. `decode` returns
an `Instruction` such as `Mul { a: Src::Imm(3), b: Src::Pos(5), dst: Dst::Pos(5) }`
plus its width. That intermediate representation pays off three times:

- **Printing.** `Display for Instruction` is a one-instruction disassembler,
  and every trace line in the debugger comes from it.
- **Debugging.** The debugger hook receives the decoded `&Instruction`, so it
  knows what's about to happen without re-decoding.
- **Types as rules.** `Dst` has no immediate variant. A write to an immediate
  operand is rejected *during decoding* (`CpuError::ImmediateWrite`), so
  `execute` can never even represent it. This style is called "parse, don't
  validate".

**Variable length.** ADD is 4 words, INPUT is 2, HALT is 1. Intcode is a
*variable-length* ISA like x86 (1 to 15 bytes per instruction). Fixed-length
ISAs like classic RISC make decoding simpler and faster, which is part of why
RISC designs pipeline so well.

**Who moves `pc`.** `execute` advances `pc` by the width, *next to* the
operation's semantics. That placement matters as soon as jumps exist: a jump
sets `pc` instead of advancing it, and only `execute` knows which happened.

**Borrowing shape.** `decode(&self)` only reads; `execute(&mut self)` writes.
`step` calls them one after another, so the shared borrow ends before the
mutable one begins. Splitting the cycle into a pure half and a mutating half
is what keeps the borrow checker happy, and it's also what lets the debugger
hook sit in between (module 06).

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| fetch / decode / execute | the three stages of the cycle | `fetch`, `decode`, `execute` |
| opcode | which operation | `OpCode` |
| operand / parameter | what it operates on | `Src`, `Dst` |
| addressing (parameter) mode | how an operand is interpreted | `ParamMode` |
| immediate / position | the value itself / the value at that address | `Src::Imm`, `Src::Pos` |
| mnemonic | assembly name of an opcode | `ADD`, `MUL` in `Display` |
| width | words in one instruction | second value from `decode` |
| IR | structured form between bytes and behaviour | `Instruction` |
| illegal instruction | a word that doesn't decode | `InvalidOpcode`, `InvalidMode`, `StrayModes`, `ImmediateWrite` |

## 4. Code tour

1. **`OpCode` and its `TryFrom<Word>`**: the numeric opcode becomes an enum,
   or an error carrying the bad value.
2. **`Decoder`**: a small cursor over memory. `next_raw` peels one mode digit
   and one operand word; `next_src` / `next_dst` turn them into typed operands;
   `finish` checks no mode digits are left over (`StrayModes`) and returns the
   width.
3. **`Cpu::decode`**: one `match` on the opcode builds the `Instruction`.
   Each arm reads exactly as many operands as the instruction has.
4. **`Display for Instruction`**: the disassembly format you see in traces.
5. **`Cpu::execute`**: one `match` on the `Instruction`. Note `checked_add`
   and `checked_mul`: overflow becomes `CpuError::Overflow` instead of a
   silent wrap.
6. **`Cpu::step`**: decode, call the debugger hook, execute.

## 5. In the real world

- x86 decoding is famously hard: prefixes, variable-length opcodes and the
  ModR/M byte (which plays the role of Intcode's mode digits) mean you can't
  tell where an instruction ends without decoding it.
- Interpreting emulators dispatch with a big `match`/`switch` like `execute`.
  Faster ones use *threaded code* (jumping straight to the next handler) or a
  *JIT* (dynamic recompilation) that translates guest code to host code.
  Self-modifying code forces a JIT to throw translations away, which is why
  module 01's von Neumann property matters for performance.

## 6. Exercises

**Predict 2.1.** Decode `102,3,5,5,99,7` by hand. What does the first
instruction look like in the trace format, what's its width, and what's in
memory after the program halts?

<details><summary>Answer</summary>

`102` → opcode `02` (MUL), mode digits `1` → parameter 1 immediate,
parameters 2 and 3 position. The trace line is `0000: MUL  #3, [5] -> [5]`,
width 4. It multiplies 3 by the 7 in cell 5 and stores 21 there; then `pc` is
4, which holds HALT. Memory ends as `102,3,5,5,99,21`.
</details>

**Predict 2.2.** Which `CpuError` does each program produce, and why?
(a) `11101,1,1,1,99` (b) `100099` (c) `42,0,0,0`

<details><summary>Answer</summary>

(a) `ImmediateWrite`: all three modes are immediate, including the
destination. (b) `StrayModes`: opcode 99 takes no parameters, but the mode
digits `1000` are not zero. (c) `InvalidOpcode { op: 42, .. }`.
</details>

**Build 2.3 — day 5 part 2 (in progress in this repo).** Opcodes 5–8 are
declared in `OpCode`. Finish them:

- Add `Instruction` variants. Decide: should jumps and comparisons share
  variants (e.g. one `Jump { if_true: bool, .. }`) or get one each? Think
  about what reads best in `execute` *and* in a trace line.
- Add `decode` arms. Which operands are `Src` and which `Dst`?
- Add `execute` arms. Jumps assign `pc` when taken and advance by the width
  when not. Where does that decision belong?
- Add mnemonics to `Display`.
- Write a test per opcode with a program you design by hand.

Notice what you *don't* change: the debugger. Watchpoints compare values
(D6), so they work for new opcodes unchanged; traces print through `Display`.

**Stretch 2.4 — decode cache.** Decoding the same loop body over and over is
wasted work. Cache `(Instruction, width)` by `pc`. Then ask: what has to
happen in `write` to keep the cache correct, given module 01's self-modifying
code? You've just met the central problem of JIT emulators.

## 7. Check yourself

### Quiz

**1. In the word `1002`, what are the opcode and the parameter modes?**

- (a) opcode 10; modes 0 and 2
- (b) opcode 02 (MUL); parameter 1 position, parameter 2 immediate, parameter 3 position
- (c) opcode 02 (MUL); parameter 1 immediate, parameter 2 position, parameter 3 position
- (d) opcode 1002

<details><summary>Answer</summary>

**(b)** The last two digits are the opcode. The remaining digits are modes
read right to left: the `0` next to the opcode is parameter 1, the `1` is
parameter 2, and the missing third digit counts as 0.
</details>

**2. What width does the decoder return for an ADD?**

- (a) 1
- (b) 2
- (c) 3
- (d) 4

<details><summary>Answer</summary>

**(d)** One word for the opcode and modes, plus three parameters: two
sources and a destination.
</details>

**3. Why does `Dst` have no immediate variant?**

- (a) to save memory
- (b) so a write to an immediate operand can't even be represented after decoding
- (c) because Intcode has no immediate mode
- (d) because Rust enums can't express it

<details><summary>Answer</summary>

**(b)** The decoder rejects that case with `ImmediateWrite`, and the type
system guarantees `execute` never sees it. Invalid states become
unrepresentable.
</details>

**4. Which function decides how far `pc` moves after an instruction?**

- (a) `fetch`
- (b) `decode`
- (c) `execute`
- (d) the debugger hook

<details><summary>Answer</summary>

**(c)** `decode` reports the width, but `execute` applies it, because only
`execute` knows whether a jump replaced it.
</details>

### Think it through

<details><summary>Why return the width from <code>decode</code> instead of computing it in <code>execute</code>?</summary>

Only the decoder knows how many operand words it consumed. Returning it keeps
encoding knowledge in one place; `execute` just uses the number.
</details>

<details><summary>What would break if <code>execute</code> took raw words instead of an <code>Instruction</code>?</summary>

Decoding and executing would be tangled together; the debugger hook would have
nothing structured to inspect; traces would need a second decoder; and a
write to an immediate operand would have to be checked at run time instead of
being impossible to represent.
</details>

## Key takeaways

- Fetch, decode, execute is the loop inside every CPU, real or emulated.
- A decoded form (`Instruction`) serves execution, printing and debugging at once.
- Put rules in types (`Dst` has no immediate) so invalid states can't exist.

<!-- try: program=11101,1,1,1,99; label=Watch the decoder reject an immediate write -->

## Further reading

- *Computer Organization and Design: The Hardware/Software Interface*, Patterson & Hennessy, chapter 4 (the processor).
- The RISC-V specification's "base integer ISA" chapter: a clean fixed-length encoding to compare with Intcode's.
