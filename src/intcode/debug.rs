//! Debugging support for the Intcode CPU.
//!
//! ```text
//!   Session    facade    a chain of stoppoints, one resume guard, events
//!      │ drives Cpu::run_with with one private hook
//!   Debugger   binding   one call between decode and execute
//!      │ called by       primitives: NoDebug, Tracer, Pausing<S>, (A, B)
//!      │                 where S: Stoppoint = Breakpoints, Watchpoints,
//!      │                 SingleStep, (S1, S2), or your own
//!   Cpu        core      knows nothing about any of this
//! ```
//!
//! # Quick start
//!
//! ```ignore
//! let output = Session::new(&mut cpu)
//!     .input([1])
//!     .trace()           // print every instruction as it runs
//!     .break_at([6])     // pause before the instruction at 6
//!     .watch([13])       // pause whenever [13] changes: old -> new, and who wrote it
//!     .display([13])     // show [13] at every pause
//!     .run()?;           // print every event to stderr, return the outputs
//! ```
//!
//! `trace`, `break_at` and `watch` are shorthand for adding a stoppoint to
//! the session's chain. Any [`Stoppoint`] fits, including your own:
//!
//! ```ignore
//! let output = Session::new(&mut cpu)
//!     .input([1])
//!     .stop_on(Breakpoints::new([6]))
//!     .stop_on(OnOutput)              // a stoppoint you wrote
//!     .run()?;
//! // At a stop: stop.hit::<OnOutput>() gives back its typed hit.
//! ```
//!
//! To look around or patch memory at a pause, drive the session yourself:
//!
//! ```ignore
//! let mut session = Session::new(&mut cpu).input([1]).break_at([6]);
//! while let Some(event) = session.next() {
//!     if let Event::Stop(stop) = event? {
//!         eprintln!("{stop}");
//!         session.cpu_mut().write(13, 0)?; // like gdb's `set var`
//!     }
//! }
//! ```
//!
//! Every address argument is `impl IntoIterator<Item = usize>`, so `[6]`,
//! `10..14` or a `Vec` all work.
//!
//! # Design decisions
//!
//! **D1. The core stays untouched.** `Session` is built only from what `Cpu`
//! already exposes: `run_with`, `pc`, `read`, `write`. The emulator's speed and
//! correctness stay independent of the tooling, and it shows the binding is
//! enough: anything `Session` does, your own code could do too. The price: no
//! access to the private decoder, so the debugger can't list instructions
//! that haven't run yet.
//!
//! **D2. Two layers: primitives and a facade.** Primitives are tiny
//! [`Debugger`]s you pass straight to [`Cpu::run_with`] and combine with
//! tuples: good for one-offs, zero-cost when unused. [`Session`] adds the
//! policy every debugging loop needs (why did we stop, how do we resume, in
//! what order did things happen), which otherwise gets rewritten by hand in
//! every solution, like the manual `run_with` loop day 5 had.
//!
//! **D3. A stop is a real pause, not a callback.** At a stop the hook returns
//! [`Control::Break`], `run_with` returns, and only then does the session
//! report it. So the CPU is at rest when you look at it and you can have
//! `&mut Cpu` to inspect *and* patch it, as in gdb. A callback fired inside the
//! hook would only get `&Cpu`, because `run_with` still holds the CPU mutably.
//!
//! **D4. One hook, one resume guard, one stop per pause.** A `Debugger` tuple
//! of two pausing hooks, `(Breakpoints::new([6]).pausing(),
//! Watchpoints::new([13]).pausing())`, gives each its own resume guard; at a
//! pc where both fire the guards take turns and you stop three times.
//! `Session` checks every condition in a single hook call, reports them
//! together in one [`Stop`], and keeps a single `resume_at`. Since a stop can
//! have several causes, it carries a list of hits (`Stop::hits`) rather than
//! one enum variant per cause, so no cause is ever dropped. Outside a session,
//! a stoppoint tuple under one `Pausing` gets the same guarantee (D17).
//!
//! **D5. Breakpoints are level-triggered, watchpoints edge-triggered.** "pc is
//! 6" is still true right after resuming, so breakpoints need the resume
//! guard. A watchpoint fires on a *change*, and checking it moves the
//! baseline, so it can't fire twice for the same change and doesn't need a
//! guard, but isn't harmed by one either. That is why a single pausing policy
//! can serve both (D16).
//!
//! **D6. Watchpoints compare values; they don't inspect operands.** Same
//! meaning as gdb's `watch`: fire when the stored value differs from last
//! time, and report old -> new plus the instruction that just ran. It works
//! for any instruction set (new opcodes on later days need no debugger
//! change) and it catches self-modifying code. Trade-offs: writing the value a
//! cell already holds doesn't fire, and the pause lands *after* the write,
//! before the next instruction. Hardware watchpoints behave the same way: they
//! trap after the store.
//!
//! **D7. Tracing is single-stepping.** `trace()` adds a [`Trace`] stoppoint,
//! which hits before every instruction (like [`SingleStep`], plus
//! annotations: D21), and each of those pauses is yielded as a [`Stop`] that
//! prints as a trace line ([`Stop::is_step`]). Real debuggers trace the same way (x86's trap flag,
//! `PTRACE_SINGLESTEP`). The hook never prints, so trace lines, outputs and
//! stops come out of one stream in true execution order. Cost: one `run_with`
//! round trip per instruction, paid only while tracing.
//!
//! **D8. Events are data; text is a `Display` impl.** `Session` yields
//! [`Event`] values and `run` merely prints them. Tests assert on events
//! instead of capturing stderr, and you can filter or render events
//! differently without touching the debugger.
//!
//! **D9. `Session` is an `Iterator<Item = Result<Event, CpuError>>`.** That's
//! the idiomatic shape for "produce things until done", and it brings
//! `filter`, `take` and `collect` for free. It yields nothing after `Halted`
//! or an error, nor after `NeedsInput` until you `feed` it. Use
//! `while let Some(e) = s.next()` rather than `for` when you need `s.cpu()`
//! inside the loop, because `for` borrows the session for the whole loop. (A
//! std `Iterator` can't hand out items that borrow the iterator itself, so the
//! CPU can't travel inside an event.)
//!
//! **D10. Bad addresses fail before the first instruction.** Every breakpoint,
//! watch and display address is checked with `cpu.read` on the first
//! `next()`, and an out-of-range one comes back as `CpuError::OutOfBounds`.
//! Reusing the core's error type needs no new error enum and no core change
//! (D1). Not caught yet: a breakpoint on an operand cell, which is in bounds
//! but never a pc. That needs a static listing of the program.
//!
//! **D11. Changes made while paused are yours.** On resume the watch baseline
//! is re-read without firing, so a `cpu_mut().write(13, 0)` at a stop is never
//! reported later as a watch hit blamed on the program.
//!
//! **D12. The session borrows the CPU mutably for its whole life.** While a
//! `Session` exists nothing else can run the CPU behind its back. The borrow
//! checker enforces "one controller at a time", the rule `ptrace` enforces
//! with one tracer per process. Reach the CPU through `cpu()` / `cpu_mut()`.
//!
//! **D13. Builders by value, collections ordered.** Builder methods take
//! `self` and return it, so a whole configuration reads as one expression
//! ending in `run()`. Breakpoints, watches and displays live in `BTreeSet` /
//! `BTreeMap`, so validation, stops and displays come out in address order
//! and output stays deterministic.
//!
//! **D14. Conditions are separate from pausing.** Breakpoints and watchpoints
//! only answer "does this instruction hit?" ([`Stoppoint::check`]). Deciding
//! to pause and how to resume lives in exactly two places: [`Pausing`] for
//! standalone use, and the session's hook. This is the classic "separate
//! mechanism from policy": conditions compose because they only answer
//! questions, while policies clash because each one wants to control the
//! CPU. The same goes for output: [`Tracer`] and `Session` both render a
//! [`Location`], so a trace line looks the same whichever one printed it.
//!
//! **D15. One trait for conditions: [`Stoppoint`].** `check(&mut self, cpu,
//! at) -> Option<Self::Hit>` covers both a pure lookup (breakpoints, `Hit =
//! ()`) and a stateful comparison (watchpoints, `Hit = Vec<Change>`); the
//! associated type lets each report what it found without a shared enum.
//! `addrs()` feeds validation (D10). The name comes from LLDB, whose
//! `StoppointSite` is the common base of its breakpoint sites and
//! watchpoints. Rejected: `Condition` (it would clash with gdb's conditional
//! breakpoints, a likely future feature), `Trigger` (it would clash with
//! "level-/edge-triggered" in D5) and `Probe` (DTrace and eBPF probes observe
//! without stopping).
//!
//! **D16. One pausing policy: [`Pausing<S>`](Pausing).** It wraps any
//! stoppoint, breaks on a hit, and keeps a resume guard. The guard is required
//! for level-triggered stoppoints and harmless for edge-triggered ones (D5),
//! provided `check` runs *before* the guard is consulted, so a watch's
//! baseline moves even on resume (D11). The session's hook follows the same
//! order. `last_hit()` keeps what the stoppoint reported, so standalone
//! watches now say what changed. Pausing is a wrapper rather than a blanket
//! `impl Debugger for S` because the guard needs somewhere to live: a blanket
//! impl can't add fields.
//!
//! **D17. A stoppoint tuple is a stoppoint, and it never short-circuits.**
//! `(A, B)` hits when either side hits and reports both sides' hits. Unlike
//! the `Debugger` tuple, both sides are checked on every instruction, so no
//! watch baseline falls behind, and under one `Pausing` they share one guard:
//! one stop per pause, the D4 guarantee without a `Session`.
//!
//! **D18. A session holds a chain of stoppoints, not of debuggers.** The
//! session's hook knows nothing about breakpoints, watches or tracing: it
//! asks every member of its chain, in order, on every instruction, and keeps
//! the one resume guard. `trace`, `break_at` and `watch` are shorthand for
//! [`Session::stop_on`]. The members are [`Stoppoint`]s (conditions) rather
//! than [`Debugger`]s (policies) on purpose: two policies in one chain would
//! each pause and resume on their own and stop several times at one pc (D4,
//! D14). Anything that only observes is a stoppoint that never hits, so
//! profilers and counters fit the same chain.
//!
//! **D19. The chain is type-erased, the hits are not.** `Stoppoint` can't be
//! used as `dyn Stoppoint` (`addrs` returns `impl Iterator`, and each
//! implementation picks its own `Hit`), so the session stores a private,
//! object-safe companion trait with a blanket impl for every `Stoppoint`: the
//! "erased trait" pattern. A generic chain (`Session<(A, (B, C))>`) would avoid
//! the virtual calls, but every `stop_on` would change the session's type and
//! hits would come back as nested tuples of options. Each [`Hit`] keeps its
//! typed value as `Box<dyn Any>` tagged with the `TypeId` of the *stoppoint*
//! that produced it, since several stoppoints share `Hit = ()`;
//! `stop.hit::<Watchpoints>()` downcasts it back. [`Report`]s (label and lines)
//! are built only when the session really pauses, never per instruction. The
//! price: one virtual call per member per instruction, and members must be
//! `'static`. `Cpu::run` with `NoDebug` is untouched (D1).
//!
//! **D20. One pause, one event.** A pause yields exactly one [`Event::Stop`],
//! listing every member that hit. A breakpoint reached while tracing is one
//! stop with two hits, where the earlier design yielded a stop and a step for
//! the same instruction. A pause whose only hits come from tracing
//! stoppoints ([`Stoppoint::TRACE`]) prints as a trace line and carries no
//! displays.
//!
//! **D21. Trace lines show their work.** Each line made by [`Trace`] carries
//! the instruction's raw words, so the decoding can be checked against memory
//! (`1008 21 8 20` must read as `EQ [21], #8 -> [20]`), and the value of every
//! cell it reads or writes, taken *before* it runs: the next line shows the
//! effect. The value an INPUT read is shown after the fact, as `>> input x`
//! before the following instruction, mirroring `<< output x`. The CPU's input
//! queue isn't part of the binding (D1), so the tracer remembers the last
//! instruction it saw: if that was an INPUT and `pc` has moved on, the INPUT
//! completed and its cell holds the value. (An unmoved `pc` means a resume or
//! a blocked INPUT retrying.) Finding the operands takes one exhaustive
//! `match` over `Instruction` with no `_` arm, so a new opcode on a later day
//! is a compile error in the tracer instead of a silently wrong line. That's
//! the opposite trade from watchpoints (D6), which never look at operands.
//!
//! **D22. Validate decoding by where instructions start.** Jumps skip parts of
//! memory, so a listing of the whole program (module 11) can't say which cells
//! execution treats as instructions. What must hold at run time is simpler:
//! no instruction starts inside one that already ran. [`Alignment`] records
//! each executed start and width and pauses on an overlap, which is what a
//! jump to the wrong target or a decoder with a wrong width produces. Widths
//! come from the same operand `match` as D21, independent of the CPU's
//! decoder, so the two cross-check each other. Self-modifying code that
//! rewrites an instruction into a different width trips it too; that's worth
//! a look anyway.

mod session;
mod stoppoint;
mod watch;

pub use session::{Event, Hit, Session, Stop};
pub use stoppoint::{Pausing, Report, Stoppoint};
pub use watch::{Change, Watchpoints};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Formatter};

use super::{Cpu, Dst, Instruction, Src, Word};

/// The operands of `ins` in the order they sit in memory: `Some(addr)` for a
/// cell it reads or writes, `None` for an immediate value. The instruction's
/// width is one more than this list's length.
///
/// One exhaustive `match` with no `_` arm, so adding an opcode on a later day
/// is a compile error here instead of a silently wrong trace (D21).
fn operands(ins: &Instruction) -> Vec<Option<usize>> {
    let src = |s: &Src| match s {
        Src::Pos(addr) => Some(*addr),
        Src::Imm(_) => None,
    };
    let dst = |d: &Dst| {
        let Dst::Pos(addr) = d;
        Some(*addr)
    };
    match ins {
        Instruction::Add { a, b, dst: d }
        | Instruction::Mul { a, b, dst: d }
        | Instruction::Less { a, b, dst: d }
        | Instruction::Eq { a, b, dst: d } => vec![src(a), src(b), dst(d)],
        Instruction::JmpT { a, b } | Instruction::JmpF { a, b } => vec![src(a), src(b)],
        Instruction::In { dst: d } => vec![dst(d)],
        Instruction::Out { src: s } => vec![src(s)],
        Instruction::Halt => vec![],
    }
}

/// An instruction and the address it was decoded at.
///
/// Lives with the primitives rather than in `session` so that `Tracer` can
/// use it without the bottom layer depending on the facade (D2, D14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub pc: usize,
    pub ins: Instruction,
}

impl Location {
    /// The instruction a hook is being asked about right now.
    pub fn of(cpu: &Cpu, ins: &Instruction) -> Self {
        Self { pc: cpu.pc(), ins: *ins }
    }
}

impl Display for Location {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}: {}", self.pc, self.ins)
    }
}

/// What the CPU should do after a hook returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Continue,
    Break,
}

pub trait Debugger {
    /// Called once `ins` has been decoded at `cpu.pc()`, before it executes.
    fn before_exec(&mut self, _cpu: &Cpu, _ins: &Instruction) -> Control {
        Control::Continue
    }
}

/// The default used by [`Cpu::run`]: observes nothing, costs nothing.
pub struct NoDebug;

impl Debugger for NoDebug {}

/// Prints every instruction to stderr as it executes, in the same format as
/// a `Session` trace, because both render a [`Location`] (D14).
pub struct Tracer;

impl Debugger for Tracer {
    fn before_exec(&mut self, cpu: &Cpu, ins: &Instruction) -> Control {
        eprintln!("{}", Location::of(cpu, ins));
        Control::Continue
    }
}

/// Hits before executing an instruction at any of its addresses: a
/// level-triggered [`Stoppoint`] (D5).
///
/// Pure data, no pausing state. Use `.pausing()` with [`Cpu::run_with`], or
/// `Session::break_at` (D14, D16).
#[derive(Debug, Clone, Default)]
pub struct Breakpoints {
    addrs: BTreeSet<usize>,
}

impl Breakpoints {
    pub fn new(addrs: impl IntoIterator<Item = usize>) -> Self {
        let mut breakpoints = Self::default();
        breakpoints.extend(addrs);
        breakpoints
    }

    /// Whether `pc` is a breakpoint.
    pub fn contains(&self, pc: usize) -> bool {
        self.addrs.contains(&pc)
    }
}

impl Extend<usize> for Breakpoints {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, addrs: I) {
        self.addrs.extend(addrs);
    }
}

impl Stoppoint for Breakpoints {
    /// Nothing to report beyond "here": the caller already knows the pc.
    type Hit = ();

    fn check(&mut self, _cpu: &Cpu, at: Location) -> Option<()> {
        self.contains(at.pc).then_some(())
    }

    /// In ascending order.
    fn addrs(&self) -> impl Iterator<Item = usize> + '_ {
        self.addrs.iter().copied()
    }

    fn report(&self, _hit: &(), _prev: Option<Location>) -> Report {
        Report::new("breakpoint")
    }
}

/// Hits before every instruction: single-stepping expressed as a
/// [`Stoppoint`], so tracing is just one more member of a session's chain
/// (D7, D18). `SingleStep.pausing()` is a standalone single-stepper.
#[derive(Debug, Clone, Copy, Default)]
pub struct SingleStep;

impl Stoppoint for SingleStep {
    type Hit = ();

    const TRACE: bool = true;

    fn check(&mut self, _cpu: &Cpu, _at: Location) -> Option<()> {
        Some(())
    }

    fn addrs(&self) -> impl Iterator<Item = usize> + '_ {
        std::iter::empty()
    }

    fn report(&self, _hit: &(), _prev: Option<Location>) -> Report {
        Report::new("step")
    }
}

/// Single-stepping that shows its work: what `Session::trace` adds (D21).
///
/// Each trace line carries the instruction's raw words (check the decoding
/// against memory) and the current value of every cell it reads or writes.
/// After an INPUT completes, the next line is preceded by `>> input x`.
#[derive(Debug, Clone, Default)]
pub struct Trace {
    /// The last instruction this tracer was shown. If it was an INPUT and `pc`
    /// has moved on, that INPUT completed and its cell holds what it read.
    seen: Option<Location>,
}

/// What one trace line shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceHit {
    /// The value the previous instruction, an INPUT, just read.
    pub input: Option<Word>,
    /// The instruction's words in memory: opcode-and-modes, then operands.
    pub words: Vec<Word>,
    /// Each cell the instruction refers to, once, with its value before it runs.
    pub cells: Vec<(usize, Word)>,
}

impl Stoppoint for Trace {
    type Hit = TraceHit;

    const TRACE: bool = true;

    fn check(&mut self, cpu: &Cpu, at: Location) -> Option<TraceHit> {
        // Same pc twice means a resume or a blocked INPUT retrying, not a new
        // instruction, so only report an input once `pc` has moved on.
        let input = match self.seen.replace(at) {
            Some(prev) if prev.pc != at.pc => match prev.ins {
                Instruction::In { dst: Dst::Pos(addr) } => cpu.read(addr).ok(),
                _ => None,
            },
            _ => None,
        };

        let ops = operands(&at.ins);
        let words = (at.pc..=at.pc + ops.len()).filter_map(|a| cpu.read(a).ok()).collect();
        let mut cells: Vec<(usize, Word)> = Vec::new();
        for addr in ops.into_iter().flatten() {
            if !cells.iter().any(|&(seen, _)| seen == addr)
                && let Ok(value) = cpu.read(addr)
            {
                cells.push((addr, value));
            }
        }
        Some(TraceHit { input, words, cells })
    }

    fn addrs(&self) -> impl Iterator<Item = usize> + '_ {
        std::iter::empty()
    }

    fn report(&self, hit: &TraceHit, _prev: Option<Location>) -> Report {
        let words = hit.words.iter().map(Word::to_string).collect::<Vec<_>>().join(" ");
        let cells = hit.cells.iter().map(|(a, v)| format!("[{a}]={v}")).collect::<Vec<_>>().join(" ");
        let note = if cells.is_empty() { words } else { format!("{words:<18}{cells}") };
        let report = Report::new("step").note(note);
        match hit.input {
            Some(value) => report.line(format!(">> input {value}")),
            None => report,
        }
    }
}

/// Pauses when execution starts an instruction *inside* one it already ran:
/// the run-time sign of a jump to the wrong address or a decoder that got an
/// instruction's width wrong (D22). Self-modifying code that rewrites an
/// instruction into a different width trips it too, on purpose.
#[derive(Debug, Clone, Default)]
pub struct Alignment {
    /// Start → width of every instruction executed so far.
    starts: BTreeMap<usize, usize>,
}

/// Two executed instructions that overlap in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Misaligned {
    /// The instruction about to run, and its width.
    pub pc: usize,
    pub width: usize,
    /// The earlier-executed instruction it overlaps, and its width.
    pub other: usize,
    pub other_width: usize,
}

/// The widest Intcode instruction (ADD, MUL, LT, EQ: opcode + 3 operands).
const MAX_WIDTH: usize = 4;

impl Stoppoint for Alignment {
    type Hit = Misaligned;

    fn check(&mut self, _cpu: &Cpu, at: Location) -> Option<Misaligned> {
        let width = 1 + operands(&at.ins).len();
        let end = at.pc + width;
        // Only starts within MAX_WIDTH - 1 before `pc` can reach it.
        let clash = self.starts
            .range(at.pc.saturating_sub(MAX_WIDTH - 1)..end)
            .find(|&(&start, &w)| start != at.pc && at.pc < start + w)
            .map(|(&start, &w)| (start, w));
        self.starts.insert(at.pc, width);
        clash.map(|(other, other_width)| Misaligned { pc: at.pc, width, other, other_width })
    }

    fn addrs(&self) -> impl Iterator<Item = usize> + '_ {
        std::iter::empty()
    }

    fn report(&self, hit: &Misaligned, prev: Option<Location>) -> Report {
        let report = Report::new("misaligned").line(format!(
            "{:04} (width {}) overlaps the instruction run earlier at {:04} (width {})",
            hit.pc, hit.width, hit.other, hit.other_width
        ));
        match prev {
            Some(by) => report.line(format!("got here from {by}")),
            None => report,
        }
    }
}

/// Runs two debuggers on every instruction, `A` first.
///
/// If `A` breaks, `B` is not called for that instruction; it sees it on resume
/// instead. So `(Breakpoints, Tracer)` traces each instruction exactly once,
/// as it executes. Nest tuples to combine more than two.
impl<A: Debugger, B: Debugger> Debugger for (A, B) {
    fn before_exec(&mut self, cpu: &Cpu, ins: &Instruction) -> Control {
        match self.0.before_exec(cpu, ins) {
            Control::Break => Control::Break,
            Control::Continue => self.1.before_exec(cpu, ins),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intcode::Status;

    // 0: ADD [0], [0] -> [0]    (1 + 1 = 2)
    // 4: HALT
    const PROG: &str = "1,0,0,0,99";

    #[test]
    fn breakpoint_condition_is_a_plain_lookup() {
        let breakpoints = Breakpoints::new([6, 2, 6]);

        assert!(breakpoints.contains(6));
        assert!(!breakpoints.contains(4));
        assert_eq!(breakpoints.addrs().collect::<Vec<_>>(), [2, 6]); // sorted, deduplicated
    }

    #[test]
    fn single_step_pausing_stops_before_every_instruction() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let mut dbg = SingleStep.pausing();
        let mut pauses = vec![];

        let (_, mut status) = cpu.run_with(&[], &mut dbg).unwrap();
        while status == Status::Paused {
            pauses.push(cpu.pc());
            (_, status) = cpu.run_with(&[], &mut dbg).unwrap();
        }

        assert_eq!(pauses, [0, 4]); // before the ADD, before the HALT
        assert_eq!(status, Status::Halted);
    }

    #[test]
    fn location_renders_like_a_trace_line() {
        let cpu = Cpu::load(PROG).unwrap();
        let ins = Instruction::Halt;

        assert_eq!(Location::of(&cpu, &ins).to_string(), "0000: HALT");
    }

    #[test]
    fn no_breakpoints_runs_to_halt() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let (_, stop) = cpu.run_with(&[], &mut Breakpoints::new([]).pausing()).unwrap();
        assert_eq!(stop, Status::Halted);
    }

    #[test]
    fn pauses_before_executing_the_breakpoint() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let mut dbg = Breakpoints::new([0]).pausing();

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!(stop, Status::Paused);
        assert_eq!(cpu.pc(), 0);
        assert_eq!(cpu.read(0).unwrap(), 1); // ADD has not run yet
    }

    #[test]
    fn resumes_past_the_breakpoint() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let mut dbg = Breakpoints::new([0, 4]).pausing();

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!((stop, cpu.pc()), (Status::Paused, 0));

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!((stop, cpu.pc()), (Status::Paused, 4));
        assert_eq!(cpu.read(0).unwrap(), 2); // ADD ran on the way

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!(stop, Status::Halted);
    }

    /// Remembers every pc it was shown, like a `Tracer` you can assert on.
    #[derive(Default)]
    struct Recorder(Vec<usize>);

    impl Debugger for Recorder {
        fn before_exec(&mut self, cpu: &Cpu, _ins: &Instruction) -> Control {
            self.0.push(cpu.pc());
            Control::Continue
        }
    }

    #[test]
    fn pair_skips_second_debugger_while_first_breaks() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let mut dbg = (Breakpoints::new([4]).pausing(), Recorder::default());

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!(stop, Status::Paused);
        assert_eq!(dbg.1.0, [0]); // HALT at 4 not recorded yet: it hasn't run

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!(stop, Status::Halted);
        assert_eq!(dbg.1.0, [0, 4]); // recorded once, on resume
    }

    #[test]
    fn pair_breaks_when_second_debugger_breaks() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let mut dbg = (Recorder::default(), Breakpoints::new([4]).pausing());

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!((stop, cpu.pc()), (Status::Paused, 4));
        assert_eq!(dbg.0.0, [0, 4]); // first in line sees the paused pc too
    }
}
