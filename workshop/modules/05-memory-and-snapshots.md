# Module 05 — Memory models, relative addressing and snapshots

> **Big idea:** an address means nothing until a mode says how to read it;
> and a machine you can copy is a machine you can search, rewind and test.

**You'll be able to:** compute effective addresses with a base register ·
choose between dense and sparse memory · use snapshots for search and for
"going back in time".
**Code:** [`intcode.rs`](../../src/intcode.rs) (`ParamMode`, `Src`, `Dst`,
`Decoder`, `load_src`, `store_dst`, `read`, `write`) · **Intcode:** days 9, 15, 19

---

> **In plain words.** So far an operand either *is* a value or *points at*
> a cell. Day 9 adds a third option: point at a cell relative to a movable
> "base", like "three doors down from where I'm standing". And because the
> whole machine is a small bundle of data, you can copy it. Copies turn hard
> search problems into easy ones and make "undo" possible.

## 1. Intuition

"Third door on the left" only makes sense if you know where someone is
standing. Relative addressing works the same way: an operand of `-1` in
relative mode means "one cell before wherever the base currently points".
Move the base, and the same instruction touches different cells. That's how
one function body can work on different stack frames.

Snapshots are save points in a video game: copy the whole state, try
something risky, and if it goes wrong, load the copy.

**Picture it.**

```mermaid
flowchart LR
    op["operand word"] --> m{"mode digit"}
    m -- "0 position" --> pos["address = operand"]
    m -- "1 immediate" --> imm["value = operand<br/>no memory access"]
    m -- "2 relative, day 9" --> rel["address = relative_base + operand"]
    pos --> mem[("memory")]
    rel --> mem
```

*Figure 05-1. Three ways to read one operand. Only the relative mode needs extra machine state: the base.*

## 2. Concepts

**Relative base (day 9).** A third parameter mode (2) adds a *base register*
to the operand: effective address = `relative_base + operand`. A new opcode
(9) adjusts the base. This is **base + offset addressing**, the same idea as
x86's `[rbp - 8]` for a local variable: the base register marks a frame and
operands are offsets into it.

**Effective address.** Whatever the mode, an operand finally refers to one
cell: its *effective address*. Today `Src::Pos(addr)` and `Dst::Pos(addr)`
already hold effective addresses because position mode needs no arithmetic.
Relative mode forces a design decision (Build 5.2): resolve the address while
decoding, or keep "base + offset" in the IR and resolve it while executing?

**Memory that grows.** Day 9 also allows addresses beyond the loaded program,
which read as 0 until written. Two ways to model it:

- **Dense**: a `Vec` that grows (with zeros) when written past its end. Fast
  for small, contiguous use; wasteful if a program touches address 10⁹.
- **Sparse**: store only touched cells (a `HashMap`, or a `Vec` for the
  program plus a map for the rest). Handles huge addresses; slower per access.

Either way, `read` and `write` stop returning `OutOfBounds` for large
addresses. That ripples into the debugger: `Session` validates addresses by
calling `read` (D10), so with growable memory *every* address is valid and
validation has to mean something else.

**Snapshots.** Because the machine's state is just `pc`, memory, input (and
soon the relative base), cloning a `Cpu` gives an independent machine.

- **Search** (day 15): explore a maze breadth-first by cloning the CPU at
  every junction instead of replaying moves from the start.
- **Many runs** (day 19): run the same program thousands of times; cloning a
  pristine machine is cheaper than re-parsing its text.
- **Time travel**: keep snapshots while debugging and you can step
  *backwards* by restoring an earlier one.

**Determinism.** Snapshots and replay only work because Intcode is
deterministic: same state plus same input gives the same behaviour. Real
machines have timers, interrupts and other threads, which is why real
record-and-replay debuggers have to log every source of nondeterminism.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| relative / base + offset addressing | operand added to a base register | — (day 9) |
| base register | the register an offset is relative to | — (`relative_base`) |
| effective address | the cell an operand finally refers to | `Src::Pos`, `Dst::Pos` |
| dense / sparse memory | contiguous storage / only touched cells | `Vec<Word>` today |
| snapshot / save state | a copy of the complete machine state | — (`derive(Clone)`) |
| determinism | same state + input → same behaviour | the whole emulator |
| record and replay | log nondeterminism, replay exactly | — (stretch 5.5) |

## 4. Code tour

1. **`ParamMode`**: two variants today. Day 9 adds a third.
2. **`Src` / `Dst`** and `Display`: `[12]` and `#5` today. How would you
   print a relative operand so a trace is still readable?
3. **`Decoder::next_src` / `next_dst`**: where a mode turns into an operand.
   The decoder borrows memory but not the rest of the CPU. What would it need
   to resolve relative addresses?
4. **`load_src` / `store_dst`**: where operands meet memory during execute.
5. **`read` / `write`**: the bounds checks you'll change for growable memory.
6. **`#[derive(Debug)] struct Cpu`**: no `Clone` yet.

## 5. In the real world

- Stack frames: `rbp`/`rsp` on x86-64 and `fp`/`sp` on ARM are base
  registers; local variables are base + offset.
- Emulators offer **save states** and **rewind** by snapshotting the machine
  (often every frame, keeping a ring buffer).
- **rr** (from Mozilla) records a Linux program's nondeterministic inputs so
  gdb can replay it exactly, including `reverse-continue`. gdb's built-in
  `record` command does a slower version of the same thing.

## 6. Exercises

**Predict 5.1.** With `relative_base = 2000`, what's the effective address of
operand `-7` in mode 2? What is it in mode 0?

<details><summary>Answer</summary>

Mode 2: `2000 + (-7) = 1993`. Mode 0: `-7` is a negative address, which this
decoder rejects with `CpuError::NegativeAddress`.
</details>

**Build 5.2 — day 9.** Add relative mode and the adjust-base opcode. Make the
IR decision consciously:

- *Resolve at decode*: `Src::Pos(1993)`. The IR stays simple and the
  debugger sees real addresses, but a trace no longer shows the program used
  relative mode.
- *Keep it in the IR*: `Src::Rel(-7)`, resolved in `load_src` / `store_dst`.
  Traces stay faithful to the program, but every consumer of operands
  (including future debugger features like access breakpoints) needs the
  current base.

Write down which you chose and why. That note is the kind of thing D1–D22
are.

**Build 5.3 — growable memory.** Make reads past the end return 0 and writes
past the end grow memory. Then run `cargo test --lib intcode::debug`: which
debugger test breaks, and what should D10's validation mean now?

**Build 5.4 — snapshots.** Derive `Clone` for `Cpu` (what else must be
`Clone`?). Use it for day 15's breadth-first search, or to speed up day 2
part 2 by cloning one loaded machine instead of re-parsing.

**Stretch 5.5 — time travel.** Drive a `Session` by hand and push
`session.cpu().clone()` at every `Event::Stop`. Add a "go back one stop"
command that restores the previous snapshot into the CPU. What does this
version get wrong compared with rr (hint: outputs already reported)?

## 7. Check yourself

### Quiz

**1. `relative_base` is 50. What's the effective address of operand `-3` in mode 2?**

- (a) -3
- (b) 47
- (c) 53
- (d) 50

<details><summary>Answer</summary>

**(b)** Relative mode adds the operand to the base: 50 + (-3) = 47.
</details>

**2. Memory becomes growable (reads past the end return 0). What stops working in the debugger?**

- (a) breakpoints stop firing
- (b) address validation, because every read now succeeds and typos slip through
- (c) tracing
- (d) nothing

<details><summary>Answer</summary>

**(b)** `Session` validates addresses by reading them (D10). If every read
succeeds, `watch([1300])` instead of `watch([13])` is no longer caught.
</details>

**3. Why is cloning a `Cpu` a faithful snapshot?**

- (a) Rust guarantees every clone is faithful
- (b) all the state `step` reads lives in the struct, and Intcode is deterministic
- (c) Intcode memory is small
- (d) the debugger makes it so

<details><summary>Answer</summary>

**(b)** Same state plus same input gives the same behaviour. Add state
outside the struct (a global, a file) and clones stop being faithful.
</details>

**4. A program writes once to address 1,000,000,000. Which memory model fits?**

- (a) a dense `Vec` that grows to fit
- (b) a sparse map of touched cells
- (c) either, equally well
- (d) neither

<details><summary>Answer</summary>

**(b)** A dense vector would allocate a billion cells for one write. Sparse
storage pays only for cells actually used.
</details>

### Think it through

<details><summary>Why does growable memory affect the debugger at all?</summary>

The session validates breakpoint, watch and display addresses by reading
them (D10). If every read succeeds, validation no longer catches typos like
`watch([1300])`. The debugger has to pick a new definition of "valid", such
as "inside the loaded program".
</details>

<details><summary>What makes cloning a <code>Cpu</code> a correct snapshot?</summary>

Determinism plus completeness: the struct holds all the state `step` reads,
and `step` reads nothing else. If you later add state outside the struct (a
global, a file handle), clones stop being faithful.
</details>

## Key takeaways

- A mode turns an operand into a value or an effective address.
- Growable memory is a design choice (dense or sparse) with debugger consequences.
- Deterministic, self-contained state is what makes snapshots, search and replay work.

## Further reading

- *Computer Systems: A Programmer's Perspective*, chapter 3 (machine-level programs, stack frames).
- The rr project's documentation and its paper "Engineering Record And Replay For Deployability" (O'Callahan et al., USENIX ATC 2017).
