# Module 08 — Watchpoints, triggering and change detection

> **Big idea:** a breakpoint asks *where am I?*; a watchpoint asks *what
> changed?*. That one difference reshapes timing, state and resumption.

**You'll be able to:** tell level-triggered from edge-triggered conditions ·
explain why watch checks must never be skipped · implement
`Watchpoints::poll`, the open `TODO(human)` in this repo.
**Code:** [`debug/watch.rs`](../../src/intcode/debug/watch.rs) (`Watchpoints`,
`Change`, `poll`) · [`debug/session.rs`](../../src/intcode/debug/session.rs)
(`Hook::before_exec`, `stop.hit::<Watchpoints>()`, `Stop.changed_by`) ·
**Design notes:** D5, D6, D11

---

> **In plain words.** A watchpoint keeps an eye on one memory cell and
> stops the program right after its value changes, telling you the old
> value, the new value and which instruction changed it. A breakpoint reacts
> to a *place*; a watchpoint reacts to a *change*. That small difference
> changes how each must be built.

## 1. Intuition

A doorbell that rings *while* someone holds the button is level-triggered:
it keeps ringing until they let go. A doorbell that rings *once* when the
button goes down is edge-triggered: holding it does nothing more. A
breakpoint is the first kind ("we're at 6", for as long as we're at 6). A
watchpoint is the second ("`[13]` just changed", once per change).

**Picture it.**

```mermaid
flowchart TB
    subgraph level["Breakpoint on 6: level-triggered"]
        l1["check at pc 6: hit, stop"] --> l2["resume, check at pc 6: still a hit"]
        l2 -- "no guard" --> l1
        l2 -- "guard" --> l3["MUL runs"]
    end
    subgraph edge["Watch on 13: edge-triggered"]
        e1["check: -7 became -2, stop<br/>baseline is now -2"] --> e2["resume, check: -2 is -2, no hit"]
        e2 --> e3["next instruction runs"]
    end
```

*Figure 08-1. Checking a watch moves its baseline, so it can't fire twice for one change. A breakpoint's condition stays true until the guard lets the instruction through.*

<!-- try: program=3,13,1001,13,5,13,1002,13,2,13,4,13,99,0; input=-7; watch=13; label=Watch cell 13 change -->

## 2. Concepts

**Level vs edge.** The terms come from hardware interrupts: a
level-triggered interrupt is asserted while a signal line is high; an
edge-triggered one fires on the low-to-high transition. Linux's `epoll` uses
the same words: in level-triggered mode it reports a socket readable until you
drain it; in edge-triggered mode (`EPOLLET`) only when new data arrives.

| | Breakpoint (level) | Watchpoint (edge) |
|---|---|---|
| question | "is pc 6?" (now) | "did `[13]` change?" (now vs before) |
| checking it | changes nothing | moves the **baseline** |
| re-checked on resume | still true | false (already consumed) |
| needs a resume guard | yes | no (but isn't harmed by one) |
| fires | before the instruction | after the write, one instruction later |

**Baseline.** An edge needs a "before". `Watchpoints` keeps, per watched
address, the value seen at the previous poll (`seen: BTreeMap<usize,
Option<Word>>`). `None` means "never looked yet": the first poll only records.

**Why checks can't be skipped.** Skipping a breakpoint check when pc isn't
6 loses nothing. Skipping a watch check breaks two things:

- **Attribution.** The session reports `changed_by`: the instruction that ran
  last. That's only correct if exactly one instruction ran since the previous
  check.
- **The ABA problem.** If a cell goes `-7 → 0 → -7` between two checks, a
  value comparison sees no change at all.

That's why `Pausing` and the session's hook run every check *before*
consulting the resume guard, and why a stoppoint tuple never short-circuits
(module 09).

**Timing: traps, not faults.** The watch fires after the write, so the
reported `pc` is the next instruction. Hardware agrees: x86 data breakpoints
are *traps* that report after the accessing instruction completes, while
instruction breakpoints are *faults* reported before it runs (module 03).

**Changes you make are yours (D11).** If you patch a watched cell while
paused, the next check would see a change and blame the program. On resume,
the check still runs (moving the baseline) but its result is discarded, so
your patch is never reported as a watch hit.

**Watch vs display.** gdb's `watch x` *stops* when `x` changes; `display x`
just *shows* `x` at every stop. IDEs call the second a "Watch" panel, which
causes endless confusion. This repo follows gdb: `Session::watch` stops,
`Session::display` shows.

**Value watch vs access watch.** gdb also has `rwatch` (stop on read) and
`awatch` (stop on read or write). Those need to know which cells an
instruction *accesses*, not just whether a value changed. This repo's watch
compares values (D6): it works for any opcode, including ones that don't exist
yet, and it catches self-modification, at the price of missing same-value
writes.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| watchpoint / data breakpoint | stop when a location changes | `Watchpoints`, `Session::watch` |
| `rwatch` / `awatch` | stop on read / on any access | — (module 11 plan) |
| display / watch expression | show a value at each stop | `Session::display` |
| level- / edge-triggered | fires while true / on a change | `Breakpoints` / `Watchpoints` |
| baseline | the value compared against | `Watchpoints.seen` |
| ABA problem | changed and changed back looks unchanged | why checks run every step |
| attribution | which instruction caused a change | `Stop.changed_by` |

## 4. Code tour

1. **`Watchpoints` and `poll`'s doc comment** in `watch.rs`: the four rules
   your implementation must follow.
2. **`impl Stoppoint for Watchpoints`**: `check` wraps `poll`, with a fast
   path when nothing is watched.
3. **`Hook::before_exec`** in `session.rs`: checks first, then the guard,
   then "break if anything hit". Find where `changed_by` comes from.
4. **The watch tests** in `watch.rs`, `stoppoint.rs` and `session.rs`
   (eleven of them). Read them as a specification before writing code.

## 5. In the real world

- x86 debug registers can watch up to four locations of 1, 2, 4 or 8 bytes
  for writes or for reads and writes: hardware `watch` and `awatch`.
- When gdb runs out of hardware watchpoints, it falls back to **software
  watchpoints**: single-step the program and compare the value after every
  instruction. That's exactly this repo's design, and it's why software
  watchpoints are slow on real hardware.

## 6. Exercises

**Build 8.1 — implement `Watchpoints::poll`.** This is the `TODO(human)` in
`src/intcode/debug/watch.rs`. Follow the four rules in its doc comment.
`Option::replace` stores a new value and returns the old one in one call.
Done when this is green:

```bash
cargo test --lib intcode::debug
```

**Predict 8.2.** On day 5's example with input `-7`, list the stops for
`Session::new(..).watch([13]).break_at([6])`, with each stop's pc, causes,
and `changed_by`.

<details><summary>Answer</summary>

pc 2: watch, `[13]: 0 -> -7`, by 0 (INPUT). pc 6: breakpoint *and* watch,
`-7 -> -2`, by 2 (ADD), reported as one stop. pc 10: watch, `-2 -> -4`, by 6
(MUL).
</details>

**Predict 8.3.** Suppose checks ran only before every *second* instruction.
On the same program, which change would be blamed on the wrong instruction?

<details><summary>Answer</summary>

Whichever write happened on a skipped step gets reported at the next check
with `changed_by` pointing at the instruction just before that check, not the
one that wrote. With two writes in one window, the first is lost entirely
and only the net change is reported.
</details>

**Build 8.4 — an edge on a predicate.** Write a stoppoint that fires when a
cell *becomes* negative (not while it stays negative). You'll need to store
the previous boolean. Then make a level-triggered version and compare how each
behaves under `.pausing()` on a program that keeps the cell negative for
several steps.

**Stretch 8.5 — access watchpoints.** Using the decoded `Location.ins`,
write a stoppoint that fires *before* any instruction whose operands read or
write a given address. Is it level- or edge-triggered? What happens to it on
day 9 if relative addresses stay unresolved in the IR (module 05)?

## 7. Check yourself

### Quiz

**1. Which of these is edge-triggered?**

- (a) a breakpoint
- (b) a watchpoint
- (c) both
- (d) neither

<details><summary>Answer</summary>

**(b)** A watchpoint fires on a change. A breakpoint fires while the CPU is
at an address, which is a state.
</details>

**2. A watch on `[13]` fires. Where is `pc`?**

- (a) on the instruction that wrote `[13]`
- (b) on the instruction after the one that wrote it
- (c) at address 0
- (d) on the next INPUT

<details><summary>Answer</summary>

**(b)** The change is only visible after the write, so the stop lands before
the *next* instruction. That's why `Stop` carries `changed_by`.
</details>

**3. Why must watch checks run before every single instruction?**

- (a) speed
- (b) otherwise a change is blamed on the wrong instruction, and a change-and-change-back goes unseen
- (c) Rust requires it
- (d) breakpoints depend on it

<details><summary>Answer</summary>

**(b)** With exactly one instruction between checks, the last one to run is
the writer. Skip checks and both attribution and the ABA case break.
</details>

**4. You patch `[13]` while paused. What does the session report when you resume?**

- (a) a watch hit blamed on the program
- (b) nothing: the baseline moves silently
- (c) an error
- (d) a breakpoint

<details><summary>Answer</summary>

**(b)** D11: changes made while paused are yours. The resume check updates
the baseline but its result is discarded.
</details>

### Think it through

<details><summary>Why doesn't a watchpoint need a resume guard?</summary>

Checking it consumes the change by moving the baseline. On resume nothing has
changed since, so it doesn't fire again.
</details>

<details><summary>Why does <code>Pausing</code> apply a guard to watchpoints anyway?</summary>

So one policy serves every stoppoint. The guard is required for
level-triggered ones and harmless for edge-triggered ones, as long as the
check runs before the guard.
</details>

## Key takeaways

- Level-triggered conditions describe a state; edge-triggered ones describe a change.
- Edge-triggered checks keep a baseline and must never be skipped.
- Watchpoints report after the write, like hardware data breakpoints (traps).

## Further reading

- The gdb manual, section "Setting Watchpoints" (hardware vs software watchpoints).
- `man 7 epoll`: the clearest everyday explanation of level- vs edge-triggered.
