# Module 09 — Mechanism vs policy: designing parts that compose

> **Big idea:** things that answer questions compose; things that make
> decisions collide.

**You'll be able to:** split a feature into a condition and a policy ·
explain why the two tuple impls behave differently · add a new kind of stop
in a few lines.
**Code:** [`debug/stoppoint.rs`](../../src/intcode/debug/stoppoint.rs)
(`Stoppoint`, `Pausing`, the tuple impl) · [`debug.rs`](../../src/intcode/debug.rs)
(the `Debugger` tuple impl) · [`debug/session.rs`](../../src/intcode/debug/session.rs)
(`stop_on`, `DynStoppoint`, `Hit`) · **Design notes:** D14–D19

---

> **In plain words.** Breakpoints and watchpoints both answer one
> question, "should we stop here?", in different ways. This repo separates
> *answering* that question (a `Stoppoint`) from *acting* on the answer
> (pausing and resuming). Answers combine easily; actions don't. Keeping them
> apart is what lets you add a new kind of stop in a few lines.

## 1. Intuition

Two smoke detectors in one house combine trivially: if either detects smoke,
there's smoke. Two people each deciding when to evacuate do not combine
trivially: one says "go", the other says "wait", and someone has to win.
Detectors are *mechanism* (they report facts); the evacuation plan is
*policy* (it decides). Keep them apart and you can add detectors forever
while keeping one plan.

**Picture it.**

```mermaid
flowchart LR
    subgraph mech["Mechanism: Stoppoint::check answers"]
        bp["Breakpoints<br/>hit = nothing more"]
        wp["Watchpoints<br/>hit = list of changes"]
        pair["tuple of both<br/>always checks both"]
    end
    subgraph pol["Policy: decides and resumes"]
        pa["Pausing<br/>one resume guard"]
        hook["Session hook<br/>one guard, many conditions"]
    end
    bp --> pair
    wp --> pair
    pair -- "check" --> pa
    bp -- "check" --> hook
    wp -- "check" --> hook
    pa -- "Break or Continue" --> cpu["Cpu::step"]
    hook -- "Break or Continue" --> cpu
```

*Figure 09-1. Conditions flow into exactly two policies. Only the policies talk to the CPU.*

## 2. Concepts

**The split.** A debugger feature like "breakpoint" bundles two things:

- a **condition**: "does this instruction hit?" (`Stoppoint::check`)
- a **policy**: "if so, pause; on resume, let it run once" (`Pausing`, or the
  session's hook)

Before the split, `Breakpoints` and `Watchpoints` each had their own
`Debugger` impl: two policies, written differently, that fought when
combined. After it, each type only implements `Stoppoint`, and the policy
exists in exactly two places.

**The trait.**

```rust
pub trait Stoppoint {
    type Hit;                                                   // () or Vec<Change>
    fn check(&mut self, cpu: &Cpu, at: Location) -> Option<Self::Hit>;
    fn addrs(&self) -> impl Iterator<Item = usize> + '_;
    fn pausing(self) -> Pausing<Self> where Self: Sized { .. }
}
```

- The **associated type** `Hit` lets each stoppoint report what it found
  without a shared enum: breakpoints have nothing to add, watches report
  changes.
- `check` takes `&mut self` because edge-triggered stoppoints carry state
  (module 08). Level-triggered ones simply don't use it.

**The name (D15).** LLDB's internal `StoppointSite` is the common base of
breakpoint sites and watchpoints. Rejected: `Condition` (gdb already uses that
word for conditional breakpoints), `Trigger` (clashes with level-/edge-
*triggered*), `Probe` (DTrace probes observe without stopping).

**Why `Pausing` is a wrapper (D16).** The policy needs state: the resume
guard and the last hit. A blanket `impl<S: Stoppoint> Debugger for S` can't
add fields to `S`, so the policy wraps it instead, the way `BufReader<R>` adds
a buffer to any `Read`.

**Two tuples, opposite rules (D17).**

| | `Debugger` tuple `(A, B)` | `Stoppoint` tuple `(A, B)` |
|---|---|---|
| combines | policies (decisions) | conditions (facts) |
| evaluation | stops at the first `Break` | always checks both |
| why | only one may decide | each must see every instruction |
| `(break 6, watch 13)` at pc 6 | stops 3 times (guards take turns) | stops once, reports both |

**Layering.** `Location` lives in `debug.rs` with the primitives, not in
`session.rs`, because `Tracer` (a primitive) uses it. A type belongs to the
lowest layer that needs it; otherwise the bottom layer depends on the top.

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| mechanism vs policy | what can be done vs what should be done | `Stoppoint` vs `Pausing` |
| separation of concerns | each part has one reason to change | conditions vs pausing |
| combinator | builds a new X from existing Xs | the tuple impls |
| associated type | a type chosen per implementation | `Stoppoint::Hit` |
| wrapper / newtype | adds state or behaviour around a type | `Pausing<S>` |
| blanket impl | an impl for every type meeting a bound | rejected for `Pausing` |
| dyn compatibility | usable as `dyn Trait` | `Stoppoint` is not (it returns `impl Iterator`) |

## 4. Code tour

1. **`stoppoint.rs` top to bottom**: the trait, `Pausing`, the tuple impl.
   It's about 100 lines plus tests.
2. **The `Debugger` tuple impl in `debug.rs`**: read it right after the
   stoppoint one and spot the one line that differs in spirit (the `match`
   that returns early).
3. **`Hook` in `session.rs`**: it's `Pausing` over a *chain* of stoppoints
   (D18). It knows nothing about breakpoints, watches or tracing: `break_at`,
   `watch` and `trace` just add members with `stop_on`. Then read
   `DynStoppoint`, the private trait that lets one `Vec` hold different kinds
   of stoppoint (D19).
4. **The test `a_paused_pair_stops_once_where_both_hit`**: D17 as an
   executable claim.

## 5. In the real world

- The phrase comes from operating-system design: the kernel provides
  *mechanisms* (context switches, page tables) and the *policy* (which
  process runs, which page is evicted) is pluggable. X11 made it a motto.
- Rust's iterator adapters (`map`, `filter`, `chain`) are combinators over a
  mechanism (`next`); the policy (`collect`, `for`) lives at the end.
- `tower`'s `Layer` / `Service`, used across Rust's web stack, is the same
  wrapper idea as `Pausing`, applied to request handling.

## 6. Exercises

**Predict 9.1.** Fill in the stop table for
`(Breakpoints::new([6]).pausing(), Watchpoints::new([13]).pausing())` (a
`Debugger` tuple) at pc 6 on day 5's example, call by call. Then do the same
for `(Breakpoints::new([6]), Watchpoints::new([13])).pausing()`.

<details><summary>Answer</summary>

Debugger tuple: call 1, breakpoint hits → stop (watch not called). Call 2,
breakpoint's guard lets it pass; watch sees `-7 → -2` → stop. Call 3,
breakpoint's guard is empty, pc is still 6 → stop. Call 4, guard passes,
watch sees nothing new → runs. **Three stops.** Stoppoint tuple: call 1, both
hit → one stop reporting both; call 2, guard passes → runs. **One stop.**
</details>

**Build 9.2 — stop on an opcode.** Write an `OnOpcode` stoppoint (gdb would
call it a *catchpoint*) that hits before any OUTPUT, with `Hit = ()` or the
instruction. Combine it with breakpoints in one `Pausing`. How many lines
did you need?

**Build 9.3 — conditional breakpoints.** A tuple means "either". Write an
`All<(A, B)>` combinator meaning "both", then build gdb's
`break 6 if [13] < 0` from a breakpoint and a value condition. Should `All`
short-circuit? (Think about module 08 before answering.)

**Build 9.4 — module 03's step budget, revisited.** Re-implement the
watchdog as a `Stoppoint` with `Hit = usize` (the count). Compare with the
bare `Debugger` version: what can a caller now tell that it couldn't before?

**Stretch 9.5 — the chain, the other way.** `Session::stop_on` holds its
members type-erased: `Stoppoint` isn't dyn-compatible (because of `addrs`'s
`impl Iterator` and the per-implementation `Hit`), so `session.rs` adapts
every stoppoint to a private object-safe `DynStoppoint` and keeps typed hits
behind `Any` (D19). Build the other design: a generic `Session<S: Stoppoint>`
where `stop_on` returns `Session<(S, T)>`. Compare what each costs at run
time, what `stop.hit::<Watchpoints>()` turns into, and how the type of a
session with five members reads.

## 7. Check yourself

### Quiz

**1. Which is the mechanism and which is the policy?**

- (a) `Pausing` is the mechanism, `Stoppoint` the policy
- (b) `Stoppoint` is the mechanism, `Pausing` the policy
- (c) both are mechanisms
- (d) both are policies

<details><summary>Answer</summary>

**(b)** A stoppoint only answers "does this instruction hit?". `Pausing`
decides what to do about it and how to resume.
</details>

**2. Why does the `Stoppoint` tuple never short-circuit?**

- (a) laziness
- (b) edge-triggered stoppoints must see every instruction to keep their baseline current
- (c) tuples can't short-circuit in Rust
- (d) performance

<details><summary>Answer</summary>

**(b)** Skip a watch's check once and its next report is blamed on the wrong
instruction, or misses a change entirely.
</details>

**3. A `Debugger` tuple of two pausing stoppoints, `(Breakpoints::new([6]).pausing(), Watchpoints::new([13]).pausing())`, reaches a pc where both hit. How many stops?**

- (a) 1
- (b) 2
- (c) 3
- (d) infinitely many

<details><summary>Answer</summary>

**(c)** Each half keeps its own guard, so they take turns: breakpoint, watch,
breakpoint again. A single `Pausing` over a stoppoint tuple stops once.
</details>

**4. Why is `Pausing` a wrapper rather than a blanket `impl Debugger for S`?**

- (a) the resume guard and last hit need fields to live in
- (b) blanket impls are slow
- (c) coherence forbids every blanket impl
- (d) personal taste

<details><summary>Answer</summary>

**(a)** A blanket impl can't add fields to `S`. A wrapper can, the way
`BufReader<R>` adds a buffer to any reader.
</details>

### Think it through

<details><summary>Why can conditions be combined freely but policies can't?</summary>

Conditions only answer questions, so combining them is just combining
answers (or, and). Policies each want to control the CPU (pause now, resume
like this), and two controllers need an arbiter.
</details>

<details><summary>Why does the stoppoint tuple refuse to short-circuit?</summary>

Edge-triggered stoppoints update their baseline in `check`. Skipping one
would leave its baseline stale, so its next report would be blamed on the
wrong instruction or miss a change entirely.
</details>

## Key takeaways

- Split every feature into a condition (answers) and a policy (decides).
- Conditions compose freely; give the system exactly one place that decides.
- An associated type lets each condition report its own kind of hit.

## Further reading

- Per Brinch Hansen, "The Nucleus of a Multiprogramming System" (1970): an early statement of separating mechanism from policy.
- The `tower` crate's documentation, "Layer" and "Service".
