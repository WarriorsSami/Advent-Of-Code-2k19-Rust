# Module 04 — I/O, blocking and CPUs as coroutines

> **Big idea:** input and output turn a calculator into a component. A CPU
> that pauses for input is a coroutine that yields to the world.

**You'll be able to:** explain `NeedsInput` as a yield · wire several CPUs
together · choose between blocking and non-blocking input without changing
the core.
**Code:** [`intcode.rs`](../../src/intcode.rs) (`Cpu.input`, `Instruction::Input`,
`Output`, `run_with`) · [`debug/session.rs`](../../src/intcode/debug/session.rs)
(`feed`, `Event::NeedsInput`) · **Intcode:** days 5, 7, 11, 13, 17, 23

---

> **In plain words.** Input and output let an Intcode program talk to the
> world outside. When a program asks for input you haven't given yet, the
> emulator doesn't crash or wait forever: it hands control back to you,
> remembers exactly where it was, and continues once you provide more. That
> makes each CPU a building block you can connect to others.

## 1. Intuition

A phone call with someone who needs information from you: they talk until
they need a number, say "hold on, I need your account number", and wait. You
look it up, read it out, and they carry on exactly where they left off. They
didn't forget what they were doing, and they didn't hang up. That's a
*coroutine*: a computation that can pause in the middle, keep its place, and
resume when given what it asked for.

**Picture it.**

```mermaid
sequenceDiagram
    participant You as your code
    participant CPU as Cpu
    You->>CPU: run_with([])
    CPU-->>You: NeedsInput, pc still on the INPUT
    Note over You: decide what to send
    You->>CPU: run_with([-7])
    CPU->>CPU: INPUT, ADD, MUL, OUTPUT
    CPU-->>You: outputs [-4], Halted
```

*Figure 04-1. A CPU as a coroutine: it yields when it needs input and resumes where it left off.*

```mermaid
flowchart LR
    A["amp A"] -- "output → input" --> B["amp B"]
    B -- "output → input" --> C["amp C"]
    C -- "output → input" --> D["amp D"]
    D -- "output → input" --> E["amp E"]
    E -- "feedback, part 2" --> A
```

*Figure 04-2. Day 7. Part 1 is a pipeline; part 2 closes the loop, so a scheduler must take turns running each CPU until it yields.*

<!-- try: program=3,13,1001,13,5,13,1002,13,2,13,4,13,99,0; input=-7; label=Feed -7 and run to the end -->

## 2. Concepts

**Port-style I/O.** Intcode has dedicated INPUT and OUTPUT instructions, like
x86's `in` and `out`. The alternative, *memory-mapped I/O*, puts devices at
memory addresses so ordinary reads and writes talk to hardware; most modern
hardware works that way.

**The input queue.** `Cpu` owns a `VecDeque<Word>`. `run_with(input, ..)`
appends to it, and INPUT pops from the front. Because the queue lives in the
CPU, input you've provided survives across pauses: whether the run stopped for
a breakpoint or for more input, nothing is lost.

**Blocking as yielding.** When INPUT finds the queue empty, `execute` returns
`NeedsInput` without moving `pc` (module 03). From the caller's side,
`run_with` *returned*: control came back to you. Feed more and call again, and
the CPU continues mid-program. That's a **coroutine** (or *generator*), and
`NeedsInput` / `Output` are its **yield points**.

Rust's async model has the same shape: `Future::poll` returns `Pending` when
it can't make progress, and the executor polls it again later. `NeedsInput`
is `Pending` for Intcode.

**Composing machines.** Once CPUs yield, you can connect them:

- **Pipeline** (day 7 part 1): run CPU A to completion, feed its outputs to
  B, and so on.
- **Feedback loop** (day 7 part 2): the last CPU's output goes back to the
  first. No single CPU can finish first, so you need a **scheduler**: run
  each CPU until it yields, move its outputs to the next CPU's input, repeat
  until all have halted. Each CPU running until *it* decides to yield is
  **cooperative multitasking**; round-robin order is the simplest policy.
- **Network** (day 23): many CPUs exchange packets. Input there must never
  block, so an empty queue reads as `-1` (**non-blocking I/O**), and the
  system needs **idle detection** to notice when nobody is doing anything.

**Deadlock and livelock.** If every CPU waits for input nobody will send,
that's a deadlock. If they keep running without progress (polling `-1`
forever), that's a livelock. Your scheduler has to recognise both.

**Text over numbers.** Days 17, 21 and 25 send ASCII characters one word at a
time. That's a *protocol* layered on the I/O channel, the same way HTTP is
text layered on TCP.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| port I/O / MMIO | dedicated I/O instructions / devices at addresses | INPUT, OUTPUT |
| blocking / non-blocking | wait for data / return a placeholder | `NeedsInput` / day 23's `-1` |
| coroutine, generator | a computation that pauses and resumes | `run_with` + `NeedsInput` |
| yield point | where control returns to the caller | `NeedsInput`, outputs |
| scheduler, round-robin | who runs next, in turn | — (exercise 4.3) |
| cooperative multitasking | tasks run until they yield | — |
| deadlock / livelock | stuck waiting / busy without progress | days 7, 23 |

## 4. Code tour

1. **`Cpu.input: VecDeque<Word>`** and the `Input` arm of `execute`.
2. **`run_with`**: `self.input.extend(input)` first, then the loop. Note that
   outputs are *collected* and returned together when the CPU stops.
3. **`Cpu::run`**: the simple wrapper most solutions use. It ignores *why* the
   run stopped. When is that fine, and when is it a trap?
4. **`Session::feed`** and **`State::Blocked`** in `session.rs`: the
   debugger's version of the same idea. After `Event::NeedsInput` the session
   yields nothing until you feed it.

## 5. In the real world

- Unix pipes connect processes the way day 7 part 1 connects CPUs; a full or
  empty pipe *blocks* the writer or reader, which the OS scheduler handles.
- Go channels, Rust's `mpsc`, and actor systems are all "coroutines plus
  queues".
- Console emulators interleave the CPU with video and sound chips, running
  each for a slice of cycles: a scheduler with a much finer grain.

## 6. Exercises

**Predict 4.1.** On day 5's example program, what events does
`Session::new(&mut cpu)` (no `.input(..)`) yield before returning `None`?
What do you have to call to make it continue?

<details><summary>Answer</summary>

Only `Event::NeedsInput`. Then `next()` returns `None` until you call
`session.feed([...])`; after that it continues with `Output(..)` and
`Halted`.
</details>

**Predict 4.2.** `Cpu::run(&[])` on the same program returns `Ok(vec![])`.
Why is that answer misleading, and what information did `run` throw away?

<details><summary>Answer</summary>

The program didn't finish: it's blocked on its first INPUT. `run` drops the
final `Status`, so "no outputs because it halted" and "no outputs because it
is waiting" look the same. `run_with` returns the status for this reason.
</details>

**Build 4.3 — day 7.** Implement part 1 as a pipeline of five `Cpu`s using
`run`. For part 2, write a round-robin scheduler over five CPUs using
`run_with`, stopping when the last amplifier halts. Which `Status` values
does your loop have to handle, and what does each mean for the scheduler?

**Build 4.4 — non-blocking input without touching the core.** Day 23 needs an
empty queue to read as `-1`. Implement that *in the scheduler*: when a CPU
returns `NeedsInput` and you have no packet for it, call `run_with(&[-1], ..)`.
Compare with adding a "non-blocking" flag to `Cpu`. Which keeps the core
simpler, and what does each cost?

**Stretch 4.5.** Write an `Iterator` adapter over one CPU that yields its
outputs one at a time and stops on `Halted`. What should it do on
`NeedsInput`? (Hint: an iterator can't be fed mid-iteration, so the honest
answer may be "end the iteration and let the caller decide".)

## 7. Check yourself

### Quiz

**1. In Rust's async terms, what is `Status::NeedsInput` most like?**

- (a) a panic
- (b) `Poll::Pending`
- (c) `Poll::Ready`
- (d) joining a thread

<details><summary>Answer</summary>

**(b)** Both mean "I can't make progress yet; call me again later". The
caller decides when, and the computation resumes where it stopped.
</details>

**2. Why does the input queue live inside `Cpu`?**

- (a) it makes the CPU faster
- (b) queued input survives pauses and partial runs
- (c) the Intcode rules require it
- (d) to hide it from the debugger

<details><summary>Answer</summary>

**(b)** If the queue were local to `run_with`, any values not yet consumed
when the run paused would be lost when it returned.
</details>

**3. What does day 7 part 2's feedback loop need that part 1 doesn't?**

- (a) threads
- (b) a scheduler that runs each CPU until it yields and forwards its outputs
- (c) more memory
- (d) relative addressing

<details><summary>Answer</summary>

**(b)** No amplifier can finish first, so you take turns: run one until it
needs input, pass its outputs on, move to the next.
</details>

**4. `Cpu::run(&[])` returns `Ok(vec![])` for a program whose first instruction is INPUT. What really happened?**

- (a) it halted without output
- (b) it is blocked waiting for input; `run` dropped that status
- (c) it failed with an error
- (d) it skipped the INPUT

<details><summary>Answer</summary>

**(b)** `run` discards the final `Status`. Use `run_with` when you need to
know whether the program finished or is waiting.
</details>

### Think it through

<details><summary>Why does the input queue live in <code>Cpu</code> rather than in <code>run_with</code>?</summary>

So pausing doesn't lose input. If the queue were local to `run_with`, any
values not yet consumed when the run paused (for a breakpoint, say) would be
dropped when it returned.
</details>

<details><summary>What do day 7 part 2 and the debugger's <code>Session</code> have in common?</summary>

Both drive a CPU in slices: call `run_with`, inspect why it stopped, act,
call again. The scheduler acts by moving outputs to inputs; the session acts
by reporting events and letting you inspect memory.
</details>

## Key takeaways

- Blocking on input is a yield, not a failure.
- A queue inside the CPU makes pausing lossless.
- Several CPUs need a scheduler; day 7 is the gentlest introduction.

## Further reading

- The Rust Async Book, chapter "Under the Hood: Executing Futures and Tasks": `poll` and `Pending` as yields.
- *Operating Systems: Three Easy Pieces*, Arpaci-Dusseau, the "Concurrency" part (free online).
