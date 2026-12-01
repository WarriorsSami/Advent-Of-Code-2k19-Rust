# Module 07 — Breakpoints and pausing

> **Big idea:** stopping a program is easy. Stopping it *and being able to
> continue exactly where it was* is the whole art.

**You'll be able to:** trace what happens to `pc` across a pause and resume ·
explain the resume guard and its real-world twin · build one-shot breakpoints.
**Code:** [`intcode.rs`](../../src/intcode.rs) (`step`, `Status::Paused`) ·
[`debug.rs`](../../src/intcode/debug.rs) (`Breakpoints`) ·
[`debug/stoppoint.rs`](../../src/intcode/debug/stoppoint.rs) (`Pausing`) ·
**Design notes:** D3, D4, D5

---

> **In plain words.** A breakpoint says "stop before running the
> instruction at this address". Stopping is the easy part. Continuing is the
> tricky part: when you resume, the program is still sitting on that same
> address, so a naive breakpoint stops again immediately, forever. The fix is
> a one-time pass called the *resume guard*.

## 1. Intuition

You're reading a book aloud and someone says "stop at chapter 6". You stop
*before* reading chapter 6. Later they say "go on". If your rule is "stop
whenever you're at chapter 6", you'll look down, see chapter 6, and stop
again, forever. You need one extra rule: "if I've just stopped here, read on
this once". That extra rule is the resume guard.

**Picture it.**

```mermaid
sequenceDiagram
    participant You
    participant CPU as Cpu::step
    participant P as Pausing, resume_at
    You->>CPU: run_with
    CPU->>P: before_exec at pc 6
    P-->>CPU: breakpoint hit, set resume_at = 6, Break
    CPU-->>You: Paused, pc = 6, MUL not run
    You->>CPU: run_with again
    CPU->>P: before_exec at pc 6
    P-->>CPU: resume_at matches, clear it, Continue
    CPU->>CPU: execute MUL, pc = 10
    CPU->>P: before_exec at pc 10
    P-->>CPU: no hit, Continue
```

*Figure 07-1. Pause and resume at a breakpoint. The guard is set once, used once, and gone.*

<!-- try: program=3,13,1001,13,5,13,1002,13,2,13,4,13,99,0; input=-7; break=6; label=Break at 6, then continue -->

<!-- try: program=1105,1,0; break=0; label=A self-loop: count the stops -->

## 2. Concepts

**Pausing is restartable by construction.** When a hook returns
`Control::Break`, `step` returns `Status::Paused` *before* `execute`. Module
03's restartability means the paused instruction hasn't happened, `pc` points
at it, and calling `run_with` again simply decodes it again.

**Breakpoints are level-triggered.** "Is `pc` 6?" is a fact about the current
state, and it's still true right after you resume, because a pause doesn't
move `pc`. Without help, a breakpoint fires again on the very same
instruction, every time you resume. (Module 08 contrasts this with
edge-triggered watchpoints, which don't have the problem.)

**The resume guard.** `Pausing` stores `resume_at: Option<usize>` when it
returns `Break`, and on the next call `take()`s it: if the pc matches, let
the instruction run. Three details make it correct:

- it's **set in one place**, right before returning `Break`;
- it's **consumed on the very next call** whether or not it matches, so it
  can't linger and skip a later, legitimate stop;
- it **counts pauses, not pc changes**, so a loop (or a jump to itself, once
  day 5 part 2 exists) stops on every arrival.

**Real pauses (D3).** A stop is reported only after `run_with` has returned,
so the CPU is at rest and the caller can have `&mut Cpu`: inspect memory,
patch it, then continue. A callback fired from inside the hook would only get
`&Cpu`, because `run_with` still holds the CPU mutably at that moment.

**One guard per pause (D4).** If two independent pausing hooks each keep a
guard, they take turns stopping at the same pc. The session (and a stoppoint
tuple under one `Pausing`, module 09) keeps a single guard, so one pause
reports every cause at once.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| breakpoint | stop before the instruction at an address | `Breakpoints` |
| software breakpoint | patch the code with a trap instruction | — (x86 `int3`) |
| hardware breakpoint | debug registers watch the address | — (x86 `DR0`–`DR3`) |
| continue | resume until the next stop | calling `run_with` again |
| single-step (`stepi`) | run exactly one instruction | `Session::trace` |
| temporary breakpoint (`tbreak`) | removes itself after one hit | — (Build 7.3) |
| step over a breakpoint | let the paused instruction run once on resume | the resume guard |
| stop reason | why execution stopped | `stop.hit::<Breakpoints>()`, `Pausing::last_hit` |

## 4. Code tour

1. **`Cpu::step`**: `if let Control::Break = .. { return Ok(Status::Paused) }`
   before `execute`.
2. **`Breakpoints`** in `debug.rs`: just a `BTreeSet<usize>` and
   `contains`. It doesn't pause anything by itself.
3. **`Pausing::before_exec`** in `stoppoint.rs`: check, then the guard, then
   break on a hit. Read it next to the table in section 5 of module 08.
4. **Tests `pauses_before_executing_the_breakpoint` and
   `resumes_past_the_breakpoint`** in `debug.rs`: the behaviour pinned down.

## 5. In the real world

- **Software breakpoints.** gdb on x86 overwrites the first byte of the
  instruction with `0xCC` (`int3`). When it's hit, the CPU traps to the
  debugger. To continue, gdb restores the original byte, single-steps one
  instruction with the *trap flag* set, re-inserts `0xCC`, and continues.
  That dance is "stepping over the breakpoint", the hardware version of the
  resume guard.
- **Hardware breakpoints.** x86 has four debug address registers
  (`DR0`–`DR3`). No code is patched, so they work on read-only memory, but
  you only get four.
- **ptrace.** On Linux, debuggers drive the debuggee with
  `ptrace(PTRACE_CONT)` and `ptrace(PTRACE_SINGLESTEP)`, and read and write
  its memory with `PTRACE_PEEKDATA` / `PTRACE_POKEDATA`: the same
  continue/step/inspect/patch loop as `Session`.

## 6. Exercises

**Predict 7.1.** Take the resume guard out of `Pausing` (always check, never
skip). What does `cpu.run_with(&[], &mut Breakpoints::new([4]).pausing())`
do on `1,0,0,0,99` the first, second and third time you call it?

<details><summary>Answer</summary>

The first call pauses at 4. Every later call pauses at 4 again immediately:
the HALT never runs, because "pc is 4" is still true on every resume.
</details>

**Predict 7.2.** Once day 5 part 2 exists, an instruction can jump to its own
address. With a breakpoint on it, how many stops do three iterations give?
Would a guard keyed on "pc changed since last time" get it right?

<details><summary>Answer</summary>

Three stops, one per arrival: the guard is used up by each resume, so the
next arrival stops again. A "pc changed" rule would stop only once, because
pc never changes in a self-loop.
</details>

**Build 7.3 — `tbreak`.** Write a `TempBreakpoints` stoppoint that removes an
address from its set when it hits (it can, because `check` takes
`&mut self`). Test it under `.pausing()`: it should stop once at each
address, never twice.

**Build 7.4 — run to an address.** Add `Session::run_to(addr)` (or do it
outside the session with `Pausing`): continue until `pc == addr`, then stop.
How is this different from `break_at([addr])`? (gdb calls it `until` /
`advance`.)

**Stretch 7.5 — ignore counts.** gdb's `ignore 1 5` skips a breakpoint's next
five hits. Write a wrapper `IgnoreFirst<S: Stoppoint>` that swallows the first
*n* hits of any stoppoint. Notice you wrote it once and it works for
breakpoints *and* watchpoints: that's module 09's argument in miniature.

## 7. Check yourself

### Quiz

**1. Why would a breakpoint without a resume guard stop forever?**

- (a) `pc` doesn't move during a pause, so "pc is 6" is still true on resume
- (b) memory gets corrupted
- (c) queued input is lost
- (d) the CPU restarts from 0

<details><summary>Answer</summary>

**(a)** A breakpoint is level-triggered: its condition describes where the
CPU *is*, and a pause doesn't change that.
</details>

**2. When is `resume_at` cleared?**

- (a) when `pc` changes
- (b) on the very next `before_exec`, whether or not it matches
- (c) after a timeout
- (d) never

<details><summary>Answer</summary>

**(b)** `take()` empties it on every call. A guard left lying around could
later skip a legitimate stop at that address.
</details>

**3. A loop runs the instruction at 6 three times, with a breakpoint on 6. How many stops?**

- (a) 1
- (b) 2
- (c) 3
- (d) infinitely many

<details><summary>Answer</summary>

**(c)** One per arrival. The guard is used up by each resume, so the next
arrival stops again, even if the loop jumps straight back to 6.
</details>

**4. How does gdb continue from a software breakpoint on x86?**

- (a) it deletes the breakpoint
- (b) it restores the original byte, single-steps, re-inserts `int3`, and continues
- (c) it restarts the program
- (d) it skips the instruction

<details><summary>Answer</summary>

**(b)** That's "stepping over the breakpoint", the hardware version of the
resume guard.
</details>

### Think it through

<details><summary>Why must <code>resume_at</code> be consumed even when the pc doesn't match?</summary>

A stale guard would wait around and later skip a legitimate stop at that
address, for example after the program jumps away and comes back.
</details>

<details><summary>What does D3 buy you that a callback API wouldn't?</summary>

`&mut Cpu` at the stop: you can patch memory or input before continuing,
like gdb's `set var`. Inside the hook you only have `&Cpu`.
</details>

## Key takeaways

- A pause happens before execute, so the paused instruction is untouched and restartable.
- Level-triggered stops need a one-shot resume guard, counted per pause, not per pc change.
- A real pause hands you `&mut Cpu`: inspect and patch before continuing (D3).

## Further reading

- Eli Bendersky, "How debuggers work" (three-part blog series): breakpoints with `ptrace` and `int3`, step by step.
- The gdb manual, chapter "Stopping and Continuing".
