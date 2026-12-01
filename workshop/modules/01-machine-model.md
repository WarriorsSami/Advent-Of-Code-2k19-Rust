# Module 01 — The machine model

> **Big idea:** a computer is an array of numbers and a finger pointing into it.

**You'll be able to:** describe an Intcode machine's complete state · explain
why "code is data" matters · predict what a tiny program does to memory.
**Code:** [`intcode.rs`](../../src/intcode.rs) (`Word`, `Cpu`, `load`, `read`, `write`) ·
[`bin/02.rs`](../../src/bin/02.rs) · **Intcode:** day 2

---

> **In plain words.** A CPU emulator is a program that pretends to be a
> computer. For Intcode, the "computer" is a list of numbers (its memory)
> plus one more number saying where it is reading (the program counter).
> Running a program means: look at the number under the pointer, do what it
> says, move the pointer, repeat.

## 1. Intuition

Picture a long strip of numbered boxes, each holding one integer, and a finger
resting on box 0. The finger reads the number under it, which says "add" or
"multiply" or "stop"; the next few boxes say *which* boxes to use. The machine
does the work, moves the finger past what it just read, and repeats.

That's the whole machine. Everything else in this workshop is either a richer
way to interpret the numbers (modules 02–05) or a way to watch the finger move
(modules 06–11).

**Picture it.**

```mermaid
flowchart LR
    text["puzzle input<br/>1,0,0,0,99"] -- "Cpu::load parses" --> mem
    subgraph cpu["Cpu: the whole machine state"]
        pc["pc = 0"]
        mem["memory<br/>1, 0, 0, 0, 99"]
        inq["input queue"]
    end
    pc -- "points into" --> mem
    mem -- "word at pc" --> step(("step"))
    inq -- "INPUT pops" --> step
    step -- "writes results" --> mem
    step -- "moves" --> pc
```

*Figure 01-1. Everything `step` reads lives inside `Cpu`: the pointer, the memory and the input queue.*

<!-- try: program=1,0,0,0,99; label=Run the five-cell program -->

## 2. Concepts

**State.** An Intcode CPU is fully described by three things: the program
counter (`pc`, the finger), the memory (the strip) and the queue of pending
input. If you copy those three, you have a second machine that will behave
identically from that point on. Module 05 builds on that.

**Words.** Each memory cell holds one *word*. Real CPUs have fixed word sizes
(32 or 64 bits) and memory addressed in bytes; Intcode simplifies to one
signed 64-bit integer per cell, addressed by cell index.

**Von Neumann architecture.** Instructions and data live in the *same*
memory. Nothing marks a cell as "code" or "data": a cell is code if the finger
lands on it and data if an instruction points at it. Most general-purpose
computers work this way. The alternative, *Harvard architecture*, keeps them
in separate memories (common in microcontrollers).

**Self-modifying code.** Because code is data, a program can rewrite its own
instructions. Day 2 depends on this from the outside: you patch cells 1 and 2
before running, and those cells are the *operands* of the very first
instruction. You're not changing the input data, you're changing the program.

**Loading.** Turning a text file of comma-separated numbers into memory is
the *loader*'s job. `Cpu::load` is a loader; the text is a *memory image*.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| ISA | the instruction set a CPU implements | `OpCode`, `ParamMode` |
| word | one memory cell's worth of data | `type Word = i64` |
| address | a cell's index | `usize` everywhere |
| program counter (PC) | address of the next instruction | `Cpu.pc` |
| memory image | the initial memory contents | the puzzle input |
| loader | reads an image into memory | `Cpu::load` |
| von Neumann / Harvard | shared / separate code and data memory | one `Vec<Word>` |
| self-modifying code | a program writing cells it will execute | day 2's patches |

## 4. Code tour

1. **`Word`** at the top of `intcode.rs`. One alias, so changing the word size
   later is a one-line change. Ask yourself why it's signed.
2. **`struct Cpu`**: `pc`, `memory`, `input`. That's the machine state from
   section 2, nothing more. Notice what's *missing*: no registers, no stack.
   Intcode keeps everything in memory.
3. **`Cpu::load`**: parse, collect into `Result<Vec<_>, _>`, start at `pc = 0`.
   Collecting into a `Result` stops at the first bad number.
4. **`read` / `write`**: every memory access is bounds-checked and returns
   `CpuError::OutOfBounds` instead of panicking. An emulator must never crash
   because the *guest* program misbehaved.
5. **`bin/02.rs`**: `cpu.write(1, noun)` and `cpu.write(2, verb)` before
   `run`. Find the instruction those cells belong to.

## 5. In the real world

- x86 calls the program counter `RIP`; ARM calls it `PC`. Both are registers
  you can read in a debugger (`info registers` in gdb).
- Modern operating systems enforce **W^X** ("write xor execute"): a memory
  page is writable or executable, never both. That blocks most self-modifying
  code; JIT compilers have to flip page permissions to emit code.
- Emulators of old consoles must support self-modifying code because games
  used it for speed. It's also what makes JIT-based emulators hard (module 02).

## 6. Exercises

**Predict 1.1.** For the program `1,0,0,0,99`, which cells are code and which
are data? What is memory after it halts, and where is `pc`?

<details><summary>Answer</summary>

All five cells are code: an ADD at 0 (width 4) and a HALT at 4. But the ADD's
operands are `[0]`, `[0]` and `[0]`, so cell 0 is *also* data: the ADD reads
its own opcode (1 + 1) and overwrites it with 2. Memory ends as
`2,0,0,0,99` and `pc` stays at 4, because HALT doesn't advance it.
</details>

**Predict 1.2.** In day 2, which instruction do the patched cells 1 and 2
belong to, and what role do they play in it?

<details><summary>Answer</summary>

They are the first two operands of the instruction at address 0. Patching
them changes *which cells* that first instruction reads, so the noun and verb
are effectively part of the program.
</details>

**Build 1.3.** Write a unit test in `intcode.rs` that loads `1,0,0,0,99`,
runs it, and asserts the final memory with `read`. Then make the program
`1,0,0,0,99,` (trailing comma) and see what `load` does. Decide whether that
behaviour is right, and either fix `load` or document it in a test.

**Stretch 1.4.** Day 2 part 2 creates ten thousand fresh CPUs, re-parsing the
text each time. Measure how long that takes with `cargo solve 2 --release`,
then keep one parsed memory image and copy it per attempt. What did you have
to add to `Cpu` to make that possible? (Module 05 returns to this.)

## 7. Check yourself

### Quiz

**1. What is the complete state of an Intcode `Cpu` in this repo?**

- (a) memory only
- (b) `pc` and memory
- (c) `pc`, memory and the input queue
- (d) `pc`, memory, registers and a stack

<details><summary>Answer</summary>

**(c)** Intcode has no registers or stack. The input queue counts as state
because the values waiting in it decide what the next INPUT does.
</details>

**2. The program `1,0,0,0,99` halts. What is in cell 0?**

- (a) 1
- (b) 2
- (c) 0
- (d) 99

<details><summary>Answer</summary>

**(b)** The ADD at address 0 reads cell 0 twice (1 + 1) and writes the
result back into cell 0, overwriting its own opcode.
</details>

**3. Why can day 2's patches to cells 1 and 2 change what the program does?**

- (a) the CPU re-reads the puzzle text after patching
- (b) those cells are operands of the first instruction, because code and data share memory
- (c) Intcode has a special patch instruction
- (d) patching changes the opcode table

<details><summary>Answer</summary>

**(b)** On a von Neumann machine nothing separates code from data. Cells 1
and 2 tell the first ADD which cells to read, so patching them changes the
program itself.
</details>

**4. What does `Cpu::read` do with an address past the end of memory?**

- (a) panics
- (b) returns 0
- (c) returns `Err(CpuError::OutOfBounds)`
- (d) wraps around to address 0

<details><summary>Answer</summary>

**(c)** An emulator must never crash because the program it runs
misbehaves. Bad accesses become errors the caller can handle.
</details>

### Think it through

<details><summary>Why is it safe to say the machine's whole state is <code>pc</code>, <code>memory</code> and <code>input</code>?</summary>

Because `step` reads nothing else: every decision comes from memory at `pc`,
and the only outside value is the next queued input. Two CPUs with equal
fields behave identically. That's what makes snapshots and replay possible.
</details>

<details><summary>What would change if Intcode were a Harvard machine?</summary>

Day 2's patches would modify a separate data memory, not the instruction's
operands, so they couldn't change the program. Self-modifying code would be
impossible, and a debugger could trust a static listing forever (module 11).
</details>

## Key takeaways

- The machine is `pc` + memory + input queue. Copy those and you've copied the machine.
- Code and data share one memory, so programs (and you) can rewrite instructions.
- A misbehaving program produces an error, never a crash of the emulator.

## Further reading

- *Code: The Hidden Language of Computer Hardware and Software*, Charles Petzold: builds a computer from switches up.
- *Computer Systems: A Programmer's Perspective*, Bryant & O'Hallaron, chapter 4 (processor architecture).
