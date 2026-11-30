//! Opt-in debuggers for the Intcode CPU.
//!
//! A [`Debugger`] is handed to [`Cpu::run_with`] and called between decode and
//! execute. The CPU itself holds no debug state: with [`NoDebug`] the hook is
//! monomorphised to a constant `Continue` and optimised away.

use std::collections::HashSet;

use super::{Cpu, Instruction};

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

/// Prints every instruction to stderr as it executes.
pub struct Tracer;

impl Debugger for Tracer {
    fn before_exec(&mut self, cpu: &Cpu, ins: &Instruction) -> Control {
        eprintln!("{:04}: {ins}", cpu.pc());
        Control::Continue
    }
}

/// Pauses the run before executing an instruction at any address in `addrs`.
pub struct Breakpoints {
    addrs: HashSet<usize>,
    /// The pc this debugger last returned `Break` at, if any.
    paused_at: Option<usize>,
}

impl Breakpoints {
    pub fn new(addrs: impl IntoIterator<Item = usize>) -> Self {
        Self {
            addrs: addrs.into_iter().collect(),
            paused_at: None,
        }
    }
}

impl Debugger for Breakpoints {
    fn before_exec(&mut self, cpu: &Cpu, _ins: &Instruction) -> Control {
        // return Break when cpu.pc() is a breakpoint, but make sure
        // that calling run_with again after a pause actually moves forward.

        let has_already_stopped_at_pc = if let Some(paused_at) = self.paused_at
            && paused_at == cpu.pc()
        {
            true
        } else {
            false
        };

        if self.addrs.contains(&cpu.pc()) && !has_already_stopped_at_pc {
            self.paused_at = Some(cpu.pc());
            Control::Break
        } else {
            Control::Continue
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
    fn no_breakpoints_runs_to_halt() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let (_, stop) = cpu.run_with(&[], &mut Breakpoints::new([])).unwrap();
        assert_eq!(stop, Status::Halted);
    }

    #[test]
    fn pauses_before_executing_the_breakpoint() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let mut dbg = Breakpoints::new([0]);

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!(stop, Status::Paused);
        assert_eq!(cpu.pc(), 0);
        assert_eq!(cpu.read(0).unwrap(), 1); // ADD has not run yet
    }

    #[test]
    fn resumes_past_the_breakpoint() {
        let mut cpu = Cpu::load(PROG).unwrap();
        let mut dbg = Breakpoints::new([0, 4]);

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!((stop, cpu.pc()), (Status::Paused, 0));

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!((stop, cpu.pc()), (Status::Paused, 4));
        assert_eq!(cpu.read(0).unwrap(), 2); // ADD ran on the way

        let (_, stop) = cpu.run_with(&[], &mut dbg).unwrap();
        assert_eq!(stop, Status::Halted);
    }
}
