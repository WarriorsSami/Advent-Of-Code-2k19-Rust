# Module 03 — Control flow, run states and faults

> **Big idea:** every exit from the execution loop must say *why*, and leave
> the machine in a state it can resume from.

**You'll be able to:** name each way the loop can stop and where `pc` is
afterwards · tell a fault from a trap · design jump instructions so a
debugger can still follow them.
**Code:** [`intcode.rs`](../../src/intcode.rs) (`Status`, `CpuError`, `execute`,
`step`, `run_with`) · **Intcode:** day 5

---

> **In plain words.** A running program stops for a reason: it finished, it
> needs input, it hit something invalid, or a debugger asked it to pause. A
> good emulator always says which. When the stop wasn't the program's own
> doing, it leaves the pointer on the unfinished instruction, so that
> instruction can simply be tried again later.

## 1. Intuition

Think of a librarian reading a long list of tasks aloud. They stop for four
very different reasons: the list says "done" (*halt*); a task needs something
from you ("hand me a number": *waiting for input*); they announce a result
(*output*); or a task makes no sense ("shelve book 9999" in a 500-book
library: *fault*). In each case you'd want to know where they stopped, so you
can say "carry on" and they pick up at the right line, *without* redoing
half a task.

**Picture it.**

```mermaid
stateDiagram-v2
    [*] --> Running: run_with
    Running --> Running: instruction done, pc advanced or jumped
    Running --> NeedsInput: INPUT with an empty queue, pc stays
    Running --> Paused: hook returned Break, pc stays
    Running --> Halted: HALT, pc stays
    Running --> Failed: CpuError
    NeedsInput --> Running: run_with with more input
    Paused --> Running: run_with again
    Halted --> [*]
    Failed --> [*]
```

*Figure 03-1. The run states. Every arrow out of Running except "instruction done" leaves `pc` where it was.*

<!-- try: program=3,13,1001,13,5,13,1002,13,2,13,4,13,99,0; label=Run day 5's example with no input -->

## 2. Concepts

**Run states.** `Status` names the reasons `step` can return:

| `Status` | Meaning | Where is `pc` afterwards? |
|---|---|---|
| `Running` | one instruction done, keep going | after it (or at the jump target) |
| `Output(v)` | produced a value | after the OUTPUT |
| `NeedsInput` | INPUT found the queue empty | **on** the INPUT, unmoved |
| `Halted` | HALT executed | **on** the HALT |
| `Paused` | a debugger asked to stop | **on** the instruction, unexecuted |

`run_with` loops over `step` and returns on anything except `Running` and
`Output`, handing back the outputs collected so far.

**Restartable instructions.** Look at the bold rows. `NeedsInput` and
`Paused` leave `pc` on an instruction that *hasn't happened yet*. Calling
`run_with` again decodes it from scratch and this time it completes. That
property, "an interrupted instruction can simply run again", is exactly what
real CPUs promise for *faults*, and it's what lets the debugger pause anywhere
(module 07).

**Faults, traps, aborts.** The x86 vocabulary for exceptions is worth
learning because debuggers use it:

- A **fault** is reported *before* the instruction completes; fix the cause
  and the instruction restarts. A page fault is the classic example.
- A **trap** is reported *after* it completes; execution continues with the
  next instruction. `int3` (software breakpoint) and data breakpoints are
  traps.
- An **abort** is unrecoverable.

Intcode's `CpuError` values are aborts in practice (the run ends), while
`NeedsInput` and `Paused` behave like faults: nothing happened, try again.
Watchpoints (module 08) behave like traps: they report *after* the write.

**Checked arithmetic.** `execute` uses `checked_add` / `checked_mul` and
turns overflow into `CpuError::Overflow`. An emulator has to decide what the
*guest* machine does on overflow (wrap? trap?) instead of inheriting whatever
the host does. Intcode doesn't define it, so failing loudly is the honest
choice.

**Control flow.** Day 5 part 2 adds conditional jumps and comparisons. A jump
changes `pc` to a computed value. Two consequences for later modules:

- a loop can make the *same* instruction run many times, so a breakpoint on
  it must fire on every arrival (module 07);
- an instruction can jump to itself, so "`pc` changed" is not the same as
  "a new instruction started" (module 08's insight on edge triggering).

**Runaway programs.** With jumps comes the possibility of an infinite loop.
Real systems use a *watchdog*; emulators and test harnesses often use a step
budget. Module 09 shows how to build one without touching the core.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| run state | why the loop stopped | `Status` |
| halt | deliberate end | `Status::Halted` |
| fault / trap / abort | exception before / after / beyond recovery | see section 2 |
| restartable instruction | safe to run again from the top | INPUT, anything `Paused` |
| conditional branch | jump taken only if a condition holds | day 5 opcodes 5, 6 |
| watchdog / step budget | stop runaway code | — (exercise 3.4) |

## 4. Code tour

1. **`enum Status`** and **`enum CpuError`**: read every variant and say,
   for each, whether the run can continue.
2. **`execute`'s `Input` arm**: `pop_front()` returning `None` makes it
   `return Ok(Status::NeedsInput)` *before* touching `pc`.
3. **`execute`'s `Output` arm**: advances `pc` *then* returns
   `Status::Output(v)`. Why must it advance first?
4. **`execute`'s `Halt` arm**: returns without advancing. What would go wrong
   if a caller called `run_with` again after `Halted`?
5. **`step`**: the `Paused` path returns before `execute`, which is what makes
   pausing restartable.
6. **`run_with`**: the `match` that keeps going on `Running` / `Output` and
   returns everything else.

## 5. In the real world

- A page fault: the CPU stops before a load completes, the OS maps the page,
  and the *same* load runs again. Your program never notices.
- Pipelined CPUs promise **precise exceptions**: when an instruction faults,
  everything before it has completed and nothing after it has. An interpreter
  gets that for free because it runs one instruction at a time.
- `ud2` on x86 is an instruction that is *defined* to be illegal; Unix turns
  it into `SIGILL`. Compilers emit it for code that must never run (LLVM's
  `llvm.trap`), so hitting it means "this program reached an impossible
  state".

## 6. Exercises

**Predict 3.1.** Load `3,13,1001,13,5,13,1002,13,2,13,4,13,99,0` (day 5's
example) and call `run_with(&[], &mut NoDebug)`. What status comes back and
where is `pc`? Then call `run_with(&[-7], &mut NoDebug)`. What comes back now?

<details><summary>Answer</summary>

`NeedsInput` with `pc == 0`: the very first instruction is INPUT and the
queue is empty. The second call queues -7, re-decodes the INPUT at 0 and runs
to the end: outputs `[-4]`, status `Halted`, `pc == 12`.
</details>

**Predict 3.2.** Why does `execute` advance `pc` *before* returning
`Status::Output`, but not before returning `Status::NeedsInput`?

<details><summary>Answer</summary>

OUTPUT has completed when it returns: re-running it would emit the value
twice. INPUT has not completed: it must run again once input arrives. The
rule is "advance `pc` exactly when the instruction has taken effect".
</details>

**Build 3.3.** Finish day 5 part 2 (module 02's Build 2.3) and add a test for
a program with a loop. Run it under `Session::new(&mut cpu).trace()` and
check that the trace shows each loop iteration.

**Build 3.4 — a step budget, without touching the core.** Write a
`Debugger` that counts `before_exec` calls and returns `Control::Break` after
*n*. Use it to stop a program that loops forever. What status does
`run_with` return, and how could a caller tell "budget exhausted" apart from
"breakpoint hit"? (Module 09 gives a cleaner answer: make it a `Stoppoint`.)

**Stretch 3.5.** Decide what *should* happen if someone calls `run_with`
after `Halted`. Today it decodes HALT again and returns `Halted` again. Is
that a feature (idempotent) or a bug (silently ignoring misuse)? Defend your
choice in a test.

## 7. Check yourself

### Quiz

**1. `run_with` returns `NeedsInput`. Where is `pc`?**

- (a) just after the INPUT
- (b) on the INPUT
- (c) back at address 0
- (d) on the next OUTPUT

<details><summary>Answer</summary>

**(b)** The INPUT hasn't taken effect, so `pc` stays on it. Feed input and
call `run_with` again, and the same INPUT runs from the top.
</details>

**2. Which kind of exception is reported *after* the instruction completes?**

- (a) a fault
- (b) a trap
- (c) both
- (d) neither

<details><summary>Answer</summary>

**(b)** A trap. Faults are reported before the instruction completes, so it
can be restarted. Software breakpoints (`int3`) and data breakpoints are
traps.
</details>

**3. Why does OUTPUT advance `pc` before returning `Status::Output`?**

- (a) it's faster
- (b) the OUTPUT has completed, so running it again would emit the value twice
- (c) the debugger needs it
- (d) the Intcode rules say so

<details><summary>Answer</summary>

**(b)** The rule is "advance `pc` exactly when the instruction has taken
effect". OUTPUT has; a blocked INPUT hasn't.
</details>

**4. What does `Status::Paused` guarantee?**

- (a) the instruction at `pc` ran
- (b) the instruction at `pc` hasn't run, and can run later exactly as it would have now
- (c) memory was snapshotted
- (d) the input queue was cleared

<details><summary>Answer</summary>

**(b)** The hook runs before `execute`, so nothing has changed yet. That's
what makes a pause safe to resume from.
</details>

### Think it through

<details><summary>What makes <code>Paused</code> safe to resume from?</summary>

The hook runs after decode but before execute, and `step` returns before
`execute` is called. Nothing has changed: `pc`, memory and input are as they
were, so running the instruction later is indistinguishable from running it
now.
</details>

<details><summary>Is a watchpoint more like a fault or a trap? Why does it matter?</summary>

A trap: it reports after the write happened. It matters because the reported
`pc` is the *next* instruction, not the one that wrote. That's why `Stop` has
a separate `changed_by` field.
</details>

## Key takeaways

- Every stop says why: `Status` for normal stops, `CpuError` for broken ones.
- Advance `pc` exactly when an instruction has taken effect.
- Restartable instructions are what make blocking and pausing safe.

<!-- try: program=4,20,1001,20,1,20,1007,20,3,21,1005,21,0,99,0,0,0,0,0,0,0,0; break=0; label=Step through a loop with jumps -->

## Further reading

- Intel® 64 and IA-32 Architectures Software Developer's Manual, Volume 3, chapter 6 ("Interrupt and Exception Handling"): the source of the fault/trap/abort terms.
