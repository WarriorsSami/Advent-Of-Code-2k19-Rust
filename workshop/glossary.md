# Glossary

Terms grouped by theme. **Here** points to where the idea lives in this
repository; `—` means it isn't implemented yet. The module number tells you
where it's taught.

## The machine

| Term | Meaning | Here | Module |
|---|---|---|---|
| **Architecture / ISA** | The contract a CPU offers software: its instructions, their encoding, registers and memory model. Intcode's ISA is opcodes 1–9 and 99 with three parameter modes. | `OpCode`, `ParamMode` | 01 |
| **Word** | The unit the machine computes with and stores in one memory cell. | `Word = i64` | 01 |
| **Memory image** | The initial contents of memory, loaded before execution. Intcode programs *are* memory images. | `Cpu::load` | 01 |
| **Program counter (PC)** | The address of the next instruction. Called the *instruction pointer* (IP, `RIP`) on x86. | `Cpu.pc`, `Cpu::pc()` | 01 |
| **Von Neumann architecture** | Code and data share one memory, so programs can read and rewrite themselves. | one `memory: Vec<Word>` | 01 |
| **Harvard architecture** | Code and data live in separate memories (many microcontrollers). The opposite of von Neumann. | — | 01 |
| **Self-modifying code** | A program that writes to cells it will later execute. Day 2's patches land in operand cells. | `Cpu::write` | 01, 02 |
| **Machine state** | Everything needed to resume execution: here `pc`, `memory` and the input queue. | `Cpu` fields | 01, 05 |
| **Base register / relative base** | A register added to an operand to form an address. Intcode's relative base (day 9) works like a stack-frame pointer. | — | 05 |
| **Effective address** | The address an operand finally refers to, after applying its mode. | `Src::Pos`, `Dst::Pos` | 05 |
| **Sparse memory** | Memory that only stores cells that were touched, so huge address spaces stay cheap. | — | 05 |

## Executing instructions

| Term | Meaning | Here | Module |
|---|---|---|---|
| **Fetch–decode–execute cycle** | The loop every CPU runs: read the next word, work out its meaning, perform it. | `fetch`, `decode`, `execute`, `step` | 02 |
| **Opcode** | The part of an instruction that says which operation to perform. | `OpCode` | 02 |
| **Operand / parameter** | The values an instruction works on. | `Src`, `Dst` | 02 |
| **Addressing mode / parameter mode** | How an operand is interpreted: as a value (*immediate*), as an address (*position*, also called *direct* or *absolute*), or relative to a base. | `ParamMode`, `Decoder` | 02 |
| **Mnemonic** | The human name of an opcode in assembly text, like `ADD`. | `Display for Instruction` | 02 |
| **Instruction width / length** | How many words an instruction occupies. Intcode is *variable-length*, like x86; RISC ISAs are mostly fixed-length. | `width` from `decode` | 02 |
| **Intermediate representation (IR)** | A structured form of an instruction, between raw words and execution. | `Instruction` | 02 |
| **Interpreter** | An emulator that decodes and executes one instruction at a time. This repo's CPU is one. | `Cpu::step` | 02 |
| **JIT / dynamic recompilation** | Translating guest code to host machine code at run time for speed. Hard with self-modifying code. | — | 02 |
| **Illegal / invalid instruction** | A word that doesn't decode. x86 raises `#UD`, which Unix delivers as `SIGILL`. | `CpuError::InvalidOpcode`, `StrayModes`, `ImmediateWrite` | 02 |
| **Branch / jump** | An instruction that sets the PC instead of advancing it. *Conditional* branches decide based on a value. | day 5 part 2 | 03 |
| **Run state** | Why the execution loop stopped. | `Status` | 03 |
| **Halt** | The program ended on purpose. | `Status::Halted` | 03 |
| **Fault** | An exception reported *before* an instruction completes; the instruction can be restarted (x86 page faults). | `CpuError`; `NeedsInput` and `Paused` leave `pc` unmoved | 03 |
| **Trap** | An exception reported *after* an instruction completes (x86 `int3`, data breakpoints). | watchpoints fire after the write | 03, 08 |
| **Restartable instruction** | One that can safely run again from the top after an interruption. | INPUT after `NeedsInput` | 03 |
| **Watchdog / step budget** | A limit that stops runaway programs. | — | 03 |

## I/O and concurrency

| Term | Meaning | Here | Module |
|---|---|---|---|
| **Port I/O** | Dedicated instructions for input and output (x86 `in`/`out`). Intcode's INPUT/OUTPUT are this style. | `Instruction::Input`, `Output` | 04 |
| **Memory-mapped I/O (MMIO)** | Devices appear as memory addresses; reads and writes talk to hardware. | — | 04 |
| **Blocking / non-blocking input** | Whether a read waits for data or returns a placeholder (day 23 uses `-1`). | `Status::NeedsInput` | 04 |
| **Coroutine / generator** | A computation that can pause itself and later resume where it left off. | `run_with` returning on `NeedsInput` | 04 |
| **Yield** | Handing control back to a caller without finishing. | `NeedsInput`, `Output` | 04 |
| **Scheduler (round-robin, cooperative)** | Code that decides which of several coroutines runs next. *Cooperative*: each runs until it yields. | — (day 7) | 04 |
| **Deadlock / livelock** | Everyone waits forever / everyone keeps busy without progress. | — (days 7, 23) | 04 |

## Debugging

| Term | Meaning | Here | Module |
|---|---|---|---|
| **Debuggee / inferior** | The program being debugged (gdb says *inferior*). | the `Cpu` a `Session` borrows | 10 |
| **Instrumentation / hook / probe** | Code inserted at a point of interest to observe or control execution. | `Debugger::before_exec` | 06 |
| **Zero-cost abstraction** | An abstraction that compiles away when unused. | `NoDebug` + monomorphization | 06 |
| **Monomorphization** | Compiling a separate copy of generic code per concrete type, enabling inlining. | `run_with(&mut impl Debugger)` | 06 |
| **Trace / tracepoint / logpoint** | Recording events without stopping. A logpoint prints at a location and continues. | `Tracer`; in a session, `Trace` (annotated) or `SingleStep` (bare), and `Stop::is_step` | 06, 10 |
| **Breakpoint** | Stop before executing the instruction at an address. | `Breakpoints`, `Session::break_at` | 07 |
| **Software breakpoint** | Implemented by patching code with a trap instruction (x86 `int3`, byte `0xCC`). | — (ours are checks in the hook) | 07 |
| **Hardware breakpoint** | Implemented by CPU debug registers (x86 `DR0`–`DR3`); no code patching, limited slots. | — | 07 |
| **Single-step** | Execute exactly one instruction, then stop (x86 trap flag; `ptrace(PTRACE_SINGLESTEP)`; gdb `stepi`). | `Session::trace` | 07, 10 |
| **Continue / resume** | Let a stopped program run again. | calling `run_with` / `next()` again | 07 |
| **Resume guard / step over breakpoint** | Letting the paused instruction run once on resume so a level-triggered stop doesn't fire again. gdb removes `int3`, single-steps, reinserts. | `Pausing.resume_at`, `Hook.resume_at` | 07 |
| **Stop reason** | Why the debuggee stopped: breakpoint, watchpoint, step, signal, exit. | `Stop.hits`, `stop.hit::<Breakpoints>()` | 07, 10 |
| **Watchpoint / data breakpoint** | Stop when a memory location changes (gdb `watch`), is read (`rwatch`) or accessed (`awatch`). | `Watchpoints` | 08 |
| **Display / watch expression** | A value shown at every stop without stopping on it (gdb `display`; an IDE's Watch panel). | `Session::display` | 08 |
| **Level-triggered** | Fires *while* a condition holds; needs acknowledging or it fires again. | `Breakpoints` | 08 |
| **Edge-triggered** | Fires when a condition *changes*; consuming the change clears it. | `Watchpoints` | 08 |
| **Baseline** | The last observed value an edge-triggered check compares against. | `Watchpoints.seen` | 08 |
| **ABA problem** | A value that changes and changes back between two checks looks unchanged. | why checks run every instruction | 08 |
| **Stoppoint** | Umbrella term for anything that can stop execution: breakpoints, watchpoints, catchpoints. From LLDB's `StoppointSite`. | `Stoppoint` trait | 09 |
| **Catchpoint** | Stop on an event rather than an address (gdb `catch syscall`). | — (`break_on(OpCode)` idea) | 09, 11 |
| **Conditional breakpoint** | A breakpoint that only stops when an expression is true (gdb `break 6 if x < 0`). | — | 09 |
| **Mechanism vs policy** | Separate *how* something can be done from *what should be done*. | `Stoppoint` vs `Pausing` | 09 |
| **Facade** | One simple interface in front of several parts. | `Session` | 10 |
| **Event stream** | Facts reported in order (stopped, output, exited). Debug front ends speak this (gdb/MI, the Debug Adapter Protocol). | `Event` | 10 |
| **Attach / detach** | Taking and releasing control of a running program (`ptrace(PTRACE_ATTACH)`). | `Session::new(&mut cpu)` / dropping it | 10 |
| **Record and replay / time-travel debugging** | Recording execution so it can be replayed or run backwards (rr, gdb `record`). | — | 05, 12 |

## Static analysis

| Term | Meaning | Here | Module |
|---|---|---|---|
| **Disassembler / listing** | Turns machine words back into readable instructions with addresses (`objdump -d`). | `Display for Instruction` (one at a time) | 11 |
| **Linear sweep** | Disassemble from the start, one instruction after another. Simple; misreads data mixed into code. | — | 11 |
| **Recursive traversal** | Disassemble by following control flow from entry points. Handles data better; needs jump targets. | — | 11 |
| **Basic block / control-flow graph (CFG)** | A straight-line run of instructions with one entry and one exit / the graph of blocks connected by jumps. | — | 11 |
| **Cross-reference (xref)** | "Who reads or writes this address?", computed from the listing (IDA, Ghidra). | — | 11 |
| **Symbol / label** | A name for an address. | — | 11 |
| **Debug information (DWARF)** | Tables a compiler emits that map addresses to source lines and variables. Intcode has none. | — | 11 |

## Rust patterns used in the codebase

| Term | Meaning | Here | Module |
|---|---|---|---|
| **Split borrows** | Borrowing two fields of a struct separately so one can be `&mut` while another is `&`. | `decode(&self)` then `execute(&mut self)`; `self.cpu.run_with(.., &mut self.hook)` | 02, 06 |
| **"Parse, don't validate"** | Turn raw input into types that can't represent invalid states. | `Dst` has no `Imm` variant | 02 |
| **Associated type** | A type chosen by each trait implementation. | `Stoppoint::Hit` | 09 |
| **Wrapper / newtype** | A struct around another type that adds state or behaviour. | `Pausing<S>` | 09 |
| **Blanket impl / coherence** | An impl for every type meeting a bound; coherence rules forbid overlapping impls. | why `Pausing` is a wrapper | 09 |
| **Dyn compatibility (object safety)** | Whether a trait can be used as `dyn Trait`. Methods returning `impl Trait` prevent it. | `Stoppoint::addrs` | 09 |
| **Erased trait / type erasure** | A private object-safe trait with a blanket impl, so values of different types fit one `Vec<Box<dyn …>>`. | `DynStoppoint` in `session.rs` | 09 |
| **`Any` / downcasting** | Storing a value as `Box<dyn Any>` and getting the concrete type back with `downcast_ref`. | `Hit::get`, `stop.hit::<Watchpoints>()` | 09 |
| **Builder** | Configure with chained calls, then build or run. | `Session::new(..).break_at(..).run()` | 10 |
| **Lending iterator** | An iterator whose items borrow from the iterator itself. Not expressible with std `Iterator`. | why `Event` doesn't carry `&Cpu` | 10 |
