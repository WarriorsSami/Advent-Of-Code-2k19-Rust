# Module 10 — The debugger as a product: sessions, events, state machines

> **Big idea:** a good debugger is a stream of facts in execution order,
> plus a moment to act between them.

**You'll be able to:** follow `Session::next` through its state machine ·
explain why tracing is single-stepping · map `Event` onto a real debug
protocol.
**Code:** [`debug/session.rs`](../../src/intcode/debug/session.rs) (`Session`,
`Event`, `Stop`, `State`, `advance`, `next`, `run`) · **Design notes:** D7–D10,
D12, D13

---

> **In plain words.** A debugger has two halves: a back end that controls
> the program and a front end that shows you what happened. This repo's
> `Session` is the back end. It turns a run into a list of events ("about to
> run this", "stopped here", "printed this", "needs input", "finished") in
> the order they happened, and between events it lets you look inside the
> machine.

## 1. Intuition

A sports commentator doesn't play the game; they report it as it happens, in
order: "pass… shot… goal!". At half-time the game pauses and the pundits can
look at replays and talk before play resumes. A debugger front end is the
commentator: it turns execution into an ordered stream of events, and every
stop is a half-time where you can inspect, and even change, the game.

## 2. Concepts

**A facade (D2).** `Session` puts one builder in front of breakpoints,
watches, displays and tracing. The builder takes `self` by value (D13), so a
whole configuration is one expression:

```rust
Session::new(&mut cpu).input([-7]).trace().watch([13]).run()?;
```

**Events are data (D8).** `Session` yields `Event` values: `Stop`, `Output`,
`NeedsInput`, `Halted`. Printing is just a `Display` impl, and `run()` merely
prints each event. Tests assert on events; another front end could render them
as JSON or a GUI without touching the debugger.

**One pause, one event (D20).** Every pause yields exactly one `Stop`, and
`stop.hits` lists every stoppoint that hit there. A breakpoint reached while
tracing is one stop with two hits, not a stop plus a separate step. A stop
whose only hit is a single step (`stop.is_step()`) prints as a plain trace
line.

**Tracing is single-stepping (D7).** `trace()` adds a `Trace` stoppoint to
the session's chain, so the hook breaks before *every* instruction. Each trace
line shows the instruction's raw words and the value of every cell it touches,
and a `>> input x` line appears after each INPUT completes (D21):

```text
0000: INPUT -> [21]             3 21              [21]=0
>> input 5
0002: EQ   [21], #8 -> [20]     1008 21 8 20      [21]=5 [20]=0
``` Why not just print from inside the hook? Because outputs
come back from `run_with` in a batch when the CPU stops. If the hook printed
trace lines as they happened, an output produced at pc 10 would be printed
after the trace line for pc 12. Stopping after every instruction makes
`run_with` return outputs right away, so the stream stays in true order.
Real debuggers trace the same way: x86's trap flag, `PTRACE_SINGLESTEP`.

**An iterator (D9).** `Session` implements
`Iterator<Item = Result<Event, CpuError>>`. You get `collect`, `filter` and
friends for free. One catch: std's `Iterator` can't yield items that borrow
the iterator, so an event can't carry `&Cpu`. Instead, inspect with
`session.cpu()` between events, using `while let Some(e) = session.next()`
(a `for` loop would hold the borrow for the whole loop).

**A state machine.** `next()` is driven by four states:

```mermaid
stateDiagram-v2
    [*] --> Fresh: Session new
    Fresh --> Running: first next() validates addresses
    Fresh --> Done: an address is out of bounds
    Running --> Running: run_with paused, events queued
    Running --> Blocked: NeedsInput
    Blocked --> Running: feed with values
    Running --> Done: Halted or CpuError
    Done --> [*]
```

*Figure 10-1. The session's lifecycle. Blocked and Done both make `next()` return `None`; only `feed` brings a session back.*

<!-- try: program=3,13,1001,13,5,13,1002,13,2,13,4,13,99,0; input=-7; break=6; trace=on; label=Trace with a breakpoint at 6 -->


- **Fresh**: addresses not validated yet. The first `next()` checks every
  breakpoint, watch and display address and fails fast with
  `CpuError::OutOfBounds` (D10).
- **Blocked**: yields nothing until `feed()`, so a `while let` loop can't
  spin forever on `NeedsInput`.
- **Done**: halted or failed; yields nothing more.

**One controller (D12).** `Session<'c>` holds `&'c mut Cpu` for its whole
life. While it exists, nothing else can run that CPU. The borrow checker
enforces at compile time what `ptrace` enforces at run time: one tracer per
process.

**Determinism of output (D13).** Breakpoints, watches and displays are kept
in ordered collections, so validation errors, stop reports and displays
always come out in address order. Debug output you can diff is debug output
you can test.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| facade | one simple interface over many parts | `Session` |
| builder | configure by chaining, then run | `Session::new(..).break_at(..)` |
| debuggee / inferior | the program under the debugger | the borrowed `Cpu` |
| attach / detach | take / release control | `Session::new` / dropping it |
| event stream | ordered facts from the debuggee | `Event` |
| stopped / output / exited events | the core of every debug protocol | `Stop`, `Output`, `Halted` |
| front end / back end | UI vs the part that controls the program | `run()`'s printing vs `Session` |
| lending iterator | items borrow from the iterator | why `Event` has no `&Cpu` |

## 4. Code tour

1. **`struct Session`** fields: the CPU borrow, the hook, displays, pending
   input, the event queue, the state.
2. **`Iterator::next`**: drain the queue first; otherwise act on the state.
3. **`advance`**: one `run_with` call, then translate its `Status` into
   events. Note the order it queues: outputs first, then one `Stop` for the
   pause, whose hits are turned into reports only now (D19).
4. **`Display for Stop` and `Display for Event`**: the whole look of the
   debugger, in two short functions.
5. **The session tests**, especially `trace_yields_steps_and_outputs_in_execution_order`
   and `memory_patched_at_a_stop_is_used_and_not_blamed_on_the_program`.

## 5. In the real world

- **Debug Adapter Protocol (DAP)**, used by VS Code and many editors: the
  editor sends requests (`setBreakpoints`, `continue`, `next`,
  `variables`) and the adapter sends events (`stopped` with a reason,
  `output`, `exited`). `Event::Stop`, `Event::Output` and `Event::Halted`
  are the same three ideas.
- **gdb/MI**: gdb's machine interface reports asynchronous records such as
  `*stopped,reason="breakpoint-hit",...`. Front ends parse those instead of
  gdb's human output.
- Splitting front end and back end is why one debugger engine can power a
  terminal UI, an IDE and a remote session.

## 6. Exercises

**Predict 10.1.** On day 5's example with input `-7`, write the exact
sequence of events for `.trace().break_at([6])`, using `step N`, `stop N`,
`out V` and `halted`.

<details><summary>Answer</summary>

`step 0`, `step 2`, `stop 6`, `step 10`, `out -4`, `step 12`, `halted`.
The pause at 6 is a single stop with two hits, the breakpoint and the step
(D20). The output appears right after the OUTPUT at 10, not after HALT.
</details>

**Build 10.2 — a machine-readable front end.** The template already depends
on `tinyjson`. Write `fn to_json(event: &Event) -> String` and a
`run_json()` that prints one JSON object per line. You've built the bottom
half of a DAP adapter.

**Build 10.3 — post-mortem history.** Keep the last *N* executed
`Location`s in the hook (a ring buffer). When `run_with` returns an error,
report "crashed after: …" with that history. gdb's `record` and rr make this
idea complete.

**Stretch 10.4 — a REPL.** Read commands from stdin: `c` (continue to the
next stop), `s` (one step), `p 13` (print a cell), `w 13`, `b 6`. You'll need
breakpoints and watches you can add *after* the session starts, which the
by-value builder doesn't allow. Design the `&mut self` methods you need, and
decide whether a breakpoint added while paused at that same pc should fire
immediately. Day 25 is a perfect target.

## 7. Check yourself

### Quiz

**1. Why is tracing done by single-stepping instead of printing inside the hook?**

- (a) the output looks nicer
- (b) outputs only come back when `run_with` stops, so stopping after every instruction keeps trace lines and outputs in true order
- (c) hooks aren't allowed to print
- (d) it's faster

<details><summary>Answer</summary>

**(b)** With in-hook printing, an output produced at pc 10 would be printed
after the trace line for pc 12.
</details>

**2. Why do the examples use `while let Some(e) = s.next()` rather than `for e in s`?**

- (a) `for` loops are slower
- (b) `for` borrows the session for the whole loop, so you couldn't call `s.cpu()` inside it
- (c) style
- (d) `next` is private

<details><summary>Answer</summary>

**(b)** `while let` borrows the session only for each `next()` call,
leaving it free between events.
</details>

**3. What does the `Blocked` state prevent?**

- (a) errors
- (b) an endless stream of `NeedsInput` events in a loop
- (c) breakpoints from firing
- (d) output

<details><summary>Answer</summary>

**(b)** Without it, every `next()` would re-run the blocked INPUT, get
`NeedsInput` again, and report it again, forever.
</details>

**4. In the Debug Adapter Protocol used by VS Code, which event matches `Event::Stop`?**

- (a) `output`
- (b) `stopped`
- (c) `exited`
- (d) `initialized`

<details><summary>Answer</summary>

**(b)** DAP's `stopped` event carries a reason (breakpoint, step, data
breakpoint), just like `Stop.hits` lists every stoppoint that hit.
</details>

### Think it through

<details><summary>Why can't the hook just print trace lines itself?</summary>

Outputs are only returned when `run_with` stops, so in-hook printing would
show later instructions before earlier outputs. Single-stepping makes every
instruction a stop, keeping everything in one ordered stream (D7).
</details>

<details><summary>What would go wrong without the <code>Blocked</code> state?</summary>

After `NeedsInput`, the next `next()` would call `run_with` with no input,
get `NeedsInput` again, and yield it again, forever. A `while let` loop would
never end.
</details>

## Key takeaways

- A debugger back end produces ordered facts; the front end decides how to show them.
- Small explicit states (Fresh, Running, Blocked, Done) keep iteration finite and honest.
- One exclusive borrow of the CPU is the compile-time version of "one tracer per process".

## Further reading

- The Debug Adapter Protocol specification (microsoft.github.io/debug-adapter-protocol): its "Events" section.
- The gdb manual, chapter "The GDB/MI Interface".
