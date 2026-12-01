# Module 12 — Capstone

> **Big idea:** put the machine and the debugger to work on a real Intcode
> day, and write down your design decisions as you go.

Pick **one** track. Each ends with working code, green tests, a short demo
and at least one new design note (D23 onwards) in
[`debug.rs`](../../src/intcode/debug.rs) or a matching note for the core.

---

> **In plain words.** Time to build something real with what you've
> learned. Pick the track that excites you most: finish the computer, turn
> the debugger into a tool you'd actually use, or teach it to run backwards.
> Every track ends the same way, with working code, green tests and a written
> design decision of your own.

## Track A — Complete the machine

Finish the Intcode computer and keep the debugger working on every day.

1. Day 5 part 2 (modules 02–03), day 7 both parts (module 04), day 9
   (module 05).
2. For each new feature, answer in a design note: *did the debugger need to
   change?* Watchpoints shouldn't (D6); traces print through `Display`;
   validation changes with growable memory (module 05).
3. Demo: day 7 part 2 with one `Session` per amplifier and a watch on one
   amplifier's input cell, showing the feedback loop as events.

**Done when:** days 2, 5, 7 and 9 solve; `cargo test --lib intcode` is green;
the demo trace is readable.

## Track B — A debugger you'd actually use

Turn the library into a tool.

1. Static listing, xrefs and `break_on_write` (module 11, Builds 11.1–11.5).
2. A REPL front end with `c`, `s`, `b`, `w`, `p`, `x` (examine a range) and
   `list` around `pc` (module 10, Stretch 10.4).
3. Hit counts and ignore counts on stoppoints (module 07, Stretch 7.5).
4. Demo: play a few moves of day 25's text adventure under the debugger,
   stopping when a chosen memory cell changes.

**Done when:** you can find *why* a program produced an output without
`trace()`, using only the listing, breakpoints and watches.

## Track C — Time travel

Make "go back" a real command.

1. `derive(Clone)` for `Cpu` and snapshots at every stop (module 05).
2. Reverse-continue: run backwards to the previous stop by restoring the
   last snapshot. Then reverse-step: restore the nearest earlier snapshot
   and run forward to one instruction before the current pc.
3. Record and replay: log every input value with the step count when it was
   consumed, then replay a run exactly from the log.
4. Demo: on day 13 (the arcade game), rewind to just before the ball was
   missed.

**Done when:** reverse-step lands on exactly the previous instruction, which
a test proves by comparing against a forward trace.

---

## Writing a design note

Copy the shape of D1–D22:

> **D23. One-line decision.** What you chose. Why, in terms of what it makes
> easy or impossible. What you rejected and why. Where the trade-off bites.

If you can't name what you rejected, you haven't made a decision yet. You've
made a default.

## Review checklist

- [ ] Every new `Status` or `Event` variant is handled by every `match`
      (the compiler helps; don't silence it with `_ =>`).
- [ ] New stoppoints implement `Stoppoint`, not `Debugger` (D14), and join a session with `stop_on` (D18).
- [ ] Edge-triggered checks run on every instruction (module 08).
- [ ] The core still knows nothing about the debugger beyond the hook (D1).
- [ ] Output is deterministic: the same run gives the same text (D13).

## Final check

### Quiz

**1. Which Intcode feature first forces you to write a scheduler?**

- (a) day 2's patching
- (b) day 5's parameter modes
- (c) day 7 part 2's feedback loop
- (d) day 9's relative base

<details><summary>Answer</summary>

**(c)** Five CPUs feed each other in a ring, so none can run to completion
alone. You have to take turns.
</details>

**2. You add a new opcode. Which part of the debugger needs structural changes?**

- (a) `Watchpoints`
- (b) `Breakpoints`
- (c) none: give it a mnemonic in `Display` and traces show it
- (d) `Session`

<details><summary>Answer</summary>

**(c)** Watchpoints compare values (D6) and breakpoints compare addresses,
so neither cares which opcode ran.
</details>

**3. What do `NeedsInput` and `Paused` have in common?**

- (a) both are errors
- (b) both leave `pc` on an instruction that hasn't run yet
- (c) both clear memory
- (d) both end the program

<details><summary>Answer</summary>

**(b)** Both are restartable stops: call `run_with` again and that same
instruction runs from the top.
</details>

**4. You want to stop when `[13]` *becomes* negative. Is that level- or edge-triggered?**

- (a) level-triggered
- (b) edge-triggered
- (c) neither
- (d) both

<details><summary>Answer</summary>

**(b)** "Becomes" is a change from non-negative to negative. You need the
previous answer to detect it, exactly like a watchpoint's baseline.
</details>

**5. Which design note keeps the emulator core free of debugger knowledge?**

- (a) D1
- (b) D7
- (c) D13
- (d) D17

<details><summary>Answer</summary>

**(a)** D1: the debugger is built only from the core's public binding
(`run_with`, `pc`, `read`, `write`).
</details>
