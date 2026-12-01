# Module 06 — Observability: hooks that cost nothing

> **Big idea:** the best debugger hook costs nothing when nobody is
> listening, and doesn't make the core know who is.

**You'll be able to:** explain how `NoDebug` compiles away · compare
compile-time flags, runtime flags and generic hooks · write your own observer.
**Code:** [`intcode.rs`](../../src/intcode.rs) (`step`, `run`, `run_with`) ·
[`debug.rs`](../../src/intcode/debug.rs) (`Debugger`, `Control`, `NoDebug`,
`Tracer`, `Location`) · **Design notes:** D1, D2

---

> **In plain words.** To watch a program run, the emulator needs one spot
> where an observer can look in. This repo puts a single "hook" between
> decoding an instruction and executing it. When nobody is watching, the Rust
> compiler removes the hook entirely, so ordinary runs pay nothing for it.

## 1. Intuition

A building has a peephole in a door. If nobody looks through it, the door
works exactly as if there were no peephole. If someone does, they see
everything passing by without stopping anyone. A *hook* is a peephole the
core builds into itself at one well-chosen spot. The core doesn't know who's
looking, or whether anyone is.

**Picture it.**

```mermaid
flowchart LR
    step["Cpu::step"] -- "decoded instruction" --> hook{"dbg.before_exec"}
    hook -- "Continue" --> exec["execute"]
    hook -- "Break" --> paused(["Status::Paused"])
    nd["NoDebug: always Continue,<br/>compiled away"] -. "can be" .-> hook
    tr["Tracer: print, Continue"] -. "can be" .-> hook
    pa["Pausing over a stoppoint:<br/>Break on a hit"] -. "can be" .-> hook
    se["Session hook:<br/>all of the above"] -. "can be" .-> hook
```

*Figure 06-1. One hook, many debuggers. The caller of `run_with` picks which one fills the slot.*

<!-- try: program=3,13,1001,13,5,13,1002,13,2,13,4,13,99,0; input=-7; trace=on; label=Trace every instruction -->

## 2. Concepts

**Where this repo started.** The first version of `step` had:

```rust
if cfg!(debug_assertions) {
    eprintln!("{:#}", ins);
}
```

That's a **compile-time switch**: tracing is on in debug builds and off in
release builds, decided by the *build*, not by the caller. It works, but you
can't trace a release build, can't trace one CPU out of five, and the core
has debug code in it.

**Three ways to make code optional:**

| Approach | Who decides | Cost when off | Example |
|---|---|---|---|
| `cfg!` / `#[cfg]` | the build | zero | the original `eprintln!` |
| runtime flag (`if self.trace`) | the caller, at run time | a branch per instruction | a `trace: bool` field |
| generic hook (`impl Debugger`) | the caller, at compile time per call site | zero for `NoDebug` | today's `run_with` |

**The hook.** `step` calls `dbg.before_exec(self, &ins)` between decode and
execute. That spot is chosen carefully: the instruction is known (decoded),
but nothing has happened yet, so the hook can observe *or* veto
(`Control::Break`).

**Zero cost by monomorphization.** `run_with(&mut self, input, dbg: &mut impl
Debugger)` is generic. The compiler builds a separate copy of `run_with` for
each debugger type it's called with. For `NoDebug`, `before_exec` is the
trait's default body, which always returns `Continue`; it gets inlined, the
`if let Control::Break` becomes `if false`, and the check disappears. That's
what Rust means by a **zero-cost abstraction**. A `Box<dyn Debugger>` would
instead cost a pointer call per instruction.

**The hook is a parameter, not a field.** If the CPU stored its debugger in
`self.dbg`, then `self.dbg.before_exec(self, ..)` would borrow `self`
mutably and immutably at once, which doesn't compile. Passing the debugger as
a separate argument keeps the two borrows apart, and as a bonus each *call*
picks its debugger.

**Observers.** `Tracer` is the simplest possible debugger: print the
instruction, return `Continue`. It formats through `Location`, the same type
the session uses, so every trace line looks the same (D14).

**D1 and D2 in one breath.** The core exposes one binding (`run_with`, `pc`,
`read`, `write`) and knows nothing else about debugging (D1). On top sit two
layers: small primitives you can pass to `run_with`, and the `Session`
facade (D2, module 10).

## 3. Terminology

| Term | Meaning | Here |
|---|---|---|
| instrumentation | code added to observe a program | the hook call in `step` |
| hook / probe | a defined point where observers attach | `Debugger::before_exec` |
| observer | a hook that only looks | `Tracer` |
| tracepoint / logpoint | print and continue, without stopping | `Tracer` |
| zero-cost abstraction | compiles to nothing when unused | `NoDebug` |
| monomorphization | one compiled copy per concrete type | `run_with::<NoDebug>` |
| static / dynamic dispatch | call resolved at compile time / via a vtable | `impl Debugger` / `dyn Debugger` |

## 4. Code tour

1. **`trait Debugger`**: one method with a default body. Default methods let
   future hooks (`on_output`, `on_write`) be added without breaking existing
   debuggers.
2. **`enum Control`**: the only thing a hook can say back.
3. **`Cpu::step`**: the single call site, and the comment about reborrowing.
4. **`Cpu::run`**: just `run_with(input, &mut NoDebug)`, so every existing
   solution got the hook for free and pays nothing for it.
5. **`Tracer` and `Location::of`**: an observer in six lines.

## 5. In the real world

- The Linux kernel's **tracepoints** use *static keys*: the disabled branch is
  a no-op instruction that gets patched into a jump when someone enables the
  tracepoint. Near-zero cost when off, decided at run time: a fourth row for
  the table above.
- **DTrace / USDT probes** and **eBPF** attach observers to running programs
  without restarting them.
- Rust's `log` and `tracing` crates offer compile-time maximum levels (a
  `cfg`-style switch) *and* runtime filtering.
- Emulator authors compare **trace logs** line by line against a reference
  emulator to find bugs. NES developers use the `nestest` ROM's published log
  this way.

## 6. Exercises

**Predict 6.1.** Day 2 part 2 calls `Cpu::run` ten thousand times. Did adding
the hook make it slower? Explain using monomorphization, then check:
`cargo solve 2 --release` before and after temporarily replacing `NoDebug`
with `Tracer` (redirect stderr to `/dev/null`).

<details><summary>Answer</summary>

No measurable change with `NoDebug`: the hook inlines to nothing. With
`Tracer` it becomes much slower, mostly from formatting and writing to stderr,
which shows the cost was never in the hook mechanism itself.
</details>

**Build 6.2 — a profiler.** Write a `Debugger` that counts how many times each
mnemonic executes (map from a `&'static str` or an opcode to a count), and
print the table after day 5. You've just written an *instruction-mix
profiler*: observing is all a profiler does.

**Build 6.3.** `run_with` takes `&mut impl Debugger`. Try passing
`&mut *boxed` where `boxed: Box<dyn Debugger>`. Read the error, then fix it in
the binding by allowing unsized debuggers: give `run_with` and `step` an
explicit `D: Debugger + ?Sized` parameter. What does that change cost
`NoDebug` callers? (Nothing: they still monomorphize.)

**Stretch 6.4.** Add an `on_output(&mut self, value: Word)` hook with a
default empty body, called from `execute`'s `Output` arm. Which existing
debuggers need changes? (None, thanks to the default.) Is this a core change
in the sense of D1? Argue both ways.

## 7. Check yourself

### Quiz

**1. Why does `Cpu::run` with `NoDebug` cost nothing extra?**

- (a) an `if` skips the hook at run time
- (b) monomorphization inlines `NoDebug`'s default `Continue`, and the check disappears
- (c) `NoDebug` runs on another thread
- (d) it uses dynamic dispatch

<details><summary>Answer</summary>

**(b)** `run_with` is generic, so the compiler builds a copy for `NoDebug`
where the hook is a constant `Continue`. The branch on it is optimised out.
</details>

**2. Why does the hook sit between decode and execute?**

- (a) convention
- (b) there it can see the instruction and still prevent it
- (c) the borrow checker requires it
- (d) it's faster there

<details><summary>Answer</summary>

**(b)** Before decode it couldn't see what's coming; after execute it
couldn't stop it.
</details>

**3. Why is the debugger a parameter of `run_with` instead of a field of `Cpu`?**

- (a) so `before_exec` can receive `&Cpu` without borrowing `self` twice, and each call can pick its own debugger
- (b) struct fields are slow
- (c) traits can't be stored in fields
- (d) style preference

<details><summary>Answer</summary>

**(a)** With a field, `self.dbg.before_exec(self, ..)` borrows `self`
mutably and immutably at once, which doesn't compile.
</details>

**4. The original code used `if cfg!(debug_assertions) { eprintln!(..) }`. Who decided whether tracing happened?**

- (a) the caller
- (b) the build profile
- (c) the user, at run time
- (d) the CPU

<details><summary>Answer</summary>

**(b)** `cfg!` is decided when compiling: debug builds traced, release builds
didn't, whatever the caller wanted.
</details>

### Think it through

<details><summary>Why sit the hook between decode and execute rather than before fetch or after execute?</summary>

Before fetch it couldn't see the instruction; after execute it couldn't stop
it. Between the two it can see exactly what's about to happen and still
prevent it.
</details>

<details><summary>When is a runtime flag better than a generic hook?</summary>

When the choice must change *during* a run or can't be known at compile time
at the call site, like a debugger the user switches on from a menu. Then you
pay a branch per instruction, or use the static-keys trick.
</details>

## Key takeaways

- One well-placed hook (after decode, before execute) can observe and veto.
- Generic hooks are zero-cost when unused; `cfg!` and runtime flags each trade something away.
- The core knows the hook exists, never who's listening (D1).

## Further reading

- The Rust Book: "Generic Data Types" (its section on the performance of generics) and the chapter on trait objects (dynamic dispatch).
- Brendan Gregg, *BPF Performance Tools*: tracing in production systems.
