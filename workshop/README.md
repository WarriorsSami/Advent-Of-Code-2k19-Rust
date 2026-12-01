# Inside the Machine

### A workshop on CPU emulators and debuggers, built on Intcode

This workshop teaches how a CPU emulator works and how a debugger attaches
to one. The specimen is the Intcode computer from Advent of Code 2019, and the
reference implementation is the code in this repository:

- [`src/intcode.rs`](../src/intcode.rs): the emulator (the "core")
- [`src/intcode/debug.rs`](../src/intcode/debug.rs) and
  [`src/intcode/debug/`](../src/intcode/debug/): the debugger, with design
  notes **D1–D22** in the module docs

You don't need to know anything about hardware or debuggers going in. You do
need everyday Rust: enums with data, `match`, traits, generics, and the
difference between `&` and `&mut`.

---

## Two ways to take it

- **Interactive page.** The same course rendered as one page, with clickable
  quizzes that keep your score, live diagrams, and the **Lab**: an in-page
  Intcode machine and debugger built to mirror this repo's design. "Try it"
  buttons in the modules load examples straight into the Lab. Every module
  there also shows its raw Markdown.
- **These Markdown files.** Read them on GitHub or in your editor. Diagrams
  are mermaid (GitHub renders them), and quiz answers are folded under each
  question. `python3 workshop/build.py` regenerates the page from them.

## How every module is built

| Section | What it gives you |
|---|---|
| **Big idea** | the one sentence to remember |
| **In plain words** | the whole module in a few sentences, no jargon |
| **Intuition** | a mental model you can reason with, and a **Picture it** diagram |
| **Concepts** | the ideas, explained in general terms |
| **Terminology** | the words practitioners use, and where each lives in this repo |
| **Code tour** | a reading path through the real code, with what to notice |
| **In the real world** | the same idea in x86, gdb, LLDB, emulators, operating systems |
| **Exercises** | **Predict** (guess first, then check) · **Build** (change the code) · **Stretch** (open-ended) |
| **Check yourself** | a multiple-choice **Quiz**, then open questions to think through |
| **Key takeaways** | three lines to keep |

Two habits make the workshop work:

1. **Predict before you run.** Write your guess down. A wrong prediction is
   where a mental model gets corrected; a right one tells you it's solid.
2. **Keep the tests green.** `cargo test --lib intcode` is your safety net.
   Every Build exercise says which tests prove it.

---

## The map

```text
 Part I — The machine            Part II — The debugger              Part III — Seeing ahead
 ─────────────────────           ───────────────────────────         ──────────────────────
 01 Machine model                06 Observability & hooks            11 Static analysis
 02 Instruction cycle     ──►    07 Breakpoints & pausing     ──►    12 Capstone
 03 Control flow & faults        08 Watchpoints & triggering
 04 I/O & coroutines             09 Mechanism vs policy
 05 Memory & snapshots           10 The debugger as a product
```

| # | Module | Big idea | Intcode | Design notes |
|---|---|---|---|---|
| 01 | [Machine model](modules/01-machine-model.md) | A computer is an array of numbers and a finger pointing into it. | Day 2 | — |
| 02 | [The instruction cycle](modules/02-instruction-cycle.md) | Fetch, decode, execute, repeat: decoding turns numbers into meaning. | Days 2, 5 | — |
| 03 | [Control flow, run states & faults](modules/03-control-flow-and-faults.md) | Every exit from the loop must say *why*, and leave the machine restartable. | Day 5 | — |
| 04 | [I/O, blocking & coroutines](modules/04-io-and-coroutines.md) | Input turns a calculator into a component that yields to the world. | Days 5, 7, 23 | — |
| 05 | [Memory models & snapshots](modules/05-memory-and-snapshots.md) | Modes decide what an address means; a copyable machine is a searchable one. | Days 9, 15, 19 | — |
| 06 | [Observability & hooks](modules/06-observability-and-hooks.md) | The best hook costs nothing when nobody listens. | all | D1, D2 |
| 07 | [Breakpoints & pausing](modules/07-breakpoints-and-pausing.md) | Stopping is easy; stopping *and continuing* is the art. | Day 5 | D3, D4 |
| 08 | [Watchpoints & triggering](modules/08-watchpoints-and-triggering.md) | Breakpoints ask *where am I*; watchpoints ask *what changed*. | Days 5, 13 | D5, D6, D11 |
| 09 | [Mechanism vs policy](modules/09-mechanism-vs-policy.md) | Things that answer questions compose; things that decide collide. | — | D14–D19 |
| 10 | [The debugger as a product](modules/10-debugger-as-a-product.md) | A debugger is a stream of facts in order, plus a moment to act. | Days 7, 25 | D7–D10, D12, D13, D20, D21 |
| 11 | [Static analysis](modules/11-static-analysis.md) | Read the program before you run it, then aim. | Days 5, 9 | D10, D22 |
| 12 | [Capstone](modules/12-capstone.md) | Put it together on a real Intcode day. | 7, 9, 13, 15 | your own D23+ |

Keep the [**glossary**](glossary.md) open in a second tab.

---

## Where the Intcode days land

Each Intcode puzzle adds one machine feature, and each feature has a
debugger consequence. This table is the workshop's spine.

| Day | What the machine gains | Module | What it means for the debugger |
|---|---|---|---|
| 2 | add, multiply, halt; programs patched before running | 01, 02 | the program is data you can read and write |
| 5 | input/output, parameter modes, then jumps and comparisons | 02, 03, 04 | decoded operands; jumps create self-loops a breakpoint must handle |
| 7 | several CPUs chained, then in a feedback loop | 04 | pausing on input is a yield; one session per CPU |
| 9 | relative base addressing, memory beyond the program, big numbers | 05 | effective addresses; validation changes when memory grows |
| 11 | the CPU drives a robot through an I/O protocol | 04 | output events become a device log |
| 13 | an arcade game; outputs come in triples; memory patched to change mode | 04, 08 | watch the score cell instead of parsing all output |
| 15 | exploring a maze through I/O | 05 | cloning machine state for search; snapshots |
| 17, 21, 25 | text (ASCII) protocols over word streams; an interactive adventure | 04, 10 | a REPL front end |
| 19 | many short runs of the same program | 05 | reset and clone cost |
| 23 | fifty networked CPUs; input that never blocks | 04 | scheduling; idle detection; per-CPU sessions |

---

## The codebase at the start of the workshop

- **Emulator.** Opcodes 1–4 and 99, position and immediate modes, an input
  queue, run states `Running`, `Output`, `NeedsInput`, `Halted`, `Paused`.
  Day 5 part 2's opcodes 5–8 are declared in `OpCode` and being wired into
  `Instruction`, `decode` and `execute` (modules 02–03).
- **Debugger.** A `Debugger` hook between decode and execute; primitives
  (`NoDebug`, `Tracer`, `Pausing<S>`, tuples); the `Stoppoint` trait with
  `Breakpoints` and `Watchpoints`; and the `Session` facade with events,
  stops, displays and tracing.
- **Open exercise.** `Watchpoints::poll` is marked `TODO(human)`; module 08
  walks you through it, and 11 tests are waiting on it.

## Commands you'll use

```bash
cargo test --lib intcode                 # emulator + debugger tests
cargo test --bin 05 -- --nocapture       # day 5 with the debugger's output visible
cargo solve 5 --release                  # the real puzzle input
cargo doc --no-deps --open               # read D1–D22 rendered
```

## Running it with others

Four sessions of about three hours work well: **1** modules 01–03,
**2** 04–05, **3** 06–08, **4** 09–11 and a capstone kick-off. Pair people
on Build exercises, and do Predict exercises silently first, then compare
answers out loud before anyone runs the code.
