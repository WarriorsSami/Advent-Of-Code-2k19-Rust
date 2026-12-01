pub mod debug;

use std::collections::VecDeque;
use std::fmt;
use std::fmt::{Display, Formatter};

use debug::{Control, Debugger, NoDebug};

pub type Word = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamMode {
    Pos,
    Imm,
}

impl TryFrom<Word> for ParamMode {
    type Error = Word;

    fn try_from(v: Word) -> Result<Self, Self::Error> {
        match v {
            0 => Ok(ParamMode::Pos),
            1 => Ok(ParamMode::Imm),
            _ => Err(v),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Src {
    Pos(usize),
    Imm(Word),
}

impl Display for Src {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Src::Pos(addr) => write!(f, "[{addr}]"), // [12]    → value at address 12
            Src::Imm(v) => write!(f, "#{v}"),        // #5      → the number 5
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dst {
    Pos(usize),
}

impl Display for Dst {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Dst::Pos(addr) => write!(f, "[{addr}]"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpCode {
    Add,
    Multiply,
    Input,
    Output,
    JumpIfTrue,
    JumpIfFalse,
    LessThan,
    Equals,
    Halt,
}

impl TryFrom<Word> for OpCode {
    type Error = Word;

    fn try_from(v: Word) -> Result<Self, Self::Error> {
        match v {
            1 => Ok(OpCode::Add),
            2 => Ok(OpCode::Multiply),
            3 => Ok(OpCode::Input),
            4 => Ok(OpCode::Output),
            5 => Ok(OpCode::JumpIfTrue),
            6 => Ok(OpCode::JumpIfFalse),
            7 => Ok(OpCode::LessThan),
            8 => Ok(OpCode::Equals),
            99 => Ok(OpCode::Halt),
            v => Err(v),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    Add { a: Src, b: Src, dst: Dst },
    Mul { a: Src, b: Src, dst: Dst },
    In { dst: Dst },
    Out { src: Src },
    JmpT { a: Src, b: Src },
    JmpF { a: Src, b: Src },
    Less { a: Src, b: Src, dst: Dst },
    Eq { a: Src, b: Src, dst: Dst },
    Halt,
}

impl Display for Instruction {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Instruction::Add { a, b, dst } => write!(f, "ADD  {a}, {b} -> {dst}"),
            Instruction::Mul { a, b, dst } => write!(f, "MUL  {a}, {b} -> {dst}"),
            Instruction::In { dst } => write!(f, "INPUT -> {dst}"),
            Instruction::Out { src } => write!(f, "OUTPUT <- {src}"),
            Instruction::JmpT { a, b } => write!(f, "JMPT {a} -> {b}"),
            Instruction::JmpF { a, b } => write!(f, "JMPF {a} -> {b}"),
            Instruction::Less { a, b, dst } => write!(f, "LESS {a}, {b} -> {dst}"),
            Instruction::Eq { a, b, dst } => write!(f, "EQ   {a}, {b} -> {dst}"),
            Instruction::Halt => write!(f, "HALT"),
        }
    }
}

#[derive(Debug)]
struct Decoder<'p> {
    memory: &'p [Word],
    pc: usize,
    modes: Word,
    used: usize,
}

impl<'p> Decoder<'p> {
    fn new(memory: &'p [Word], pc: usize, modes: Word) -> Self {
        Self {
            memory,
            pc,
            modes,
            used: 0,
        }
    }

    fn next_raw(&mut self) -> Result<(ParamMode, Word), CpuError> {
        let mode: ParamMode = (self.modes % 10)
            .try_into()
            .map_err(|v| CpuError::InvalidMode {
                mode: v,
                pc: self.pc,
            })?;
        let addr = self.pc + self.used + 1;
        let word = *self
            .memory
            .get(addr)
            .ok_or(CpuError::OutOfBounds { addr })?;

        self.modes /= 10;
        self.used += 1;

        Ok((mode, word))
    }

    fn next_src(&mut self) -> Result<Src, CpuError> {
        match self.next_raw()? {
            (ParamMode::Pos, a) => Ok(Src::Pos(to_addr(a)?)),
            (ParamMode::Imm, v) => Ok(Src::Imm(v)),
        }
    }

    fn next_dst(&mut self) -> Result<Dst, CpuError> {
        match self.next_raw()? {
            (ParamMode::Pos, a) => Ok(Dst::Pos(to_addr(a)?)),
            (ParamMode::Imm, _) => Err(CpuError::ImmediateWrite { pc: self.pc }),
        }
    }

    fn finish(self, ins: Instruction) -> Result<(Instruction, usize), CpuError> {
        if self.modes != 0 {
            Err(CpuError::StrayModes { pc: self.pc })
        } else {
            Ok((ins, 1 + self.used))
        }
    }
}

fn to_addr(v: Word) -> Result<usize, CpuError> {
    usize::try_from(v).map_err(|_| CpuError::NegativeAddress { val: v })
}

#[derive(Debug)]
pub enum CpuError {
    Parse(std::num::ParseIntError),
    OutOfBounds { addr: usize },
    InvalidOpcode { op: Word, pc: usize },
    Overflow { pc: usize },
    NegativeAddress { val: Word },
    ImmediateWrite { pc: usize },
    StrayModes { pc: usize },
    InvalidMode { mode: Word, pc: usize },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Output(Word),
    NeedsInput,
    Halted,
    /// A debugger returned `Control::Break`; the instruction at `pc` has not run yet.
    Paused,
}

#[derive(Debug)]
pub struct Cpu {
    pc: usize,
    memory: Vec<Word>,
    input: VecDeque<Word>,
}

impl Cpu {
    /// Loader (what the old `fetch` actually did).
    pub fn load(input: &str) -> Result<Self, CpuError> {
        let memory = input
            .trim()
            .split(',')
            .map(|s| s.trim().parse::<Word>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(CpuError::Parse)?;
        Ok(Self {
            pc: 0,
            memory,
            input: VecDeque::new(),
        })
    }

    pub fn pc(&self) -> usize {
        self.pc
    }

    pub fn read(&self, addr: usize) -> Result<Word, CpuError> {
        self.memory
            .get(addr)
            .copied()
            .ok_or(CpuError::OutOfBounds { addr })
    }

    pub fn write(&mut self, addr: usize, val: Word) -> Result<(), CpuError> {
        *self
            .memory
            .get_mut(addr)
            .ok_or(CpuError::OutOfBounds { addr })? = val;
        Ok(())
    }

    fn load_src(&self, src: Src) -> Result<Word, CpuError> {
        match src {
            Src::Imm(v) => Ok(v),
            Src::Pos(addr) => self.read(addr),
        }
    }

    fn store_dst(&mut self, dst: Dst, v: Word) -> Result<(), CpuError> {
        let addr = match dst {
            Dst::Pos(addr) => addr,
        };

        self.write(addr, v)
    }

    /// FETCH: word at pc + offset.
    fn fetch(&self, offset: usize) -> Result<Word, CpuError> {
        self.read(self.pc + offset)
    }

    /// DECODE: &self only — no mutation, so no borrow conflicts.
    fn decode(&self) -> Result<(Instruction, usize), CpuError> {
        let word = self.fetch(0)?;
        let mut d = Decoder::new(self.memory.as_slice(), self.pc, word / 100);

        let op_code: OpCode = (word % 100)
            .try_into()
            .map_err(|op| CpuError::InvalidOpcode { op, pc: self.pc })?;

        let ins = match op_code {
            OpCode::Add => Instruction::Add {
                a: d.next_src()?,
                b: d.next_src()?,
                dst: d.next_dst()?,
            },
            OpCode::Multiply => Instruction::Mul {
                a: d.next_src()?,
                b: d.next_src()?,
                dst: d.next_dst()?,
            },
            OpCode::Input => Instruction::In { dst: d.next_dst()? },
            OpCode::Output => Instruction::Out { src: d.next_src()? },
            OpCode::JumpIfTrue => Instruction::JmpT {
                a: d.next_src()?,
                b: d.next_src()?,
            },
            OpCode::JumpIfFalse => Instruction::JmpF {
                a: d.next_src()?,
                b: d.next_src()?,
            },
            OpCode::LessThan => Instruction::Less {
                a: d.next_src()?,
                b: d.next_src()?,
                dst: d.next_dst()?,
            },
            OpCode::Equals => Instruction::Eq {
                a: d.next_src()?,
                b: d.next_src()?,
                dst: d.next_dst()?,
            },
            OpCode::Halt => Instruction::Halt,
        };

        d.finish(ins)
    }

    /// EXECUTE: owns PC advancement, so width lives next to semantics.
    fn execute(&mut self, ins: Instruction, width: usize) -> Result<Status, CpuError> {
        let pc = self.pc;

        match ins {
            Instruction::Add { a, b, dst } => {
                let v = self
                    .load_src(a)?
                    .checked_add(self.load_src(b)?)
                    .ok_or(CpuError::Overflow { pc })?;
                self.store_dst(dst, v)?;
                self.pc += width;
            }
            Instruction::Mul { a, b, dst } => {
                let v = self
                    .load_src(a)?
                    .checked_mul(self.load_src(b)?)
                    .ok_or(CpuError::Overflow { pc })?;
                self.store_dst(dst, v)?;
                self.pc += width;
            }
            Instruction::In { dst } => match self.input.pop_front() {
                None => return Ok(Status::NeedsInput),
                Some(v) => {
                    self.store_dst(dst, v)?;
                    self.pc += width;
                }
            },
            Instruction::Out { src } => {
                let v = self.load_src(src)?;
                self.pc += width;
                return Ok(Status::Output(v));
            },
            Instruction::JmpT { a, b } => {
                let a = self.load_src(a)?;
                let b = self.load_src(b)?;

                if a != 0 {
                    self.pc = usize::try_from(b).map_err(|_| CpuError::NegativeAddress { val: b })?;
                } else {
                    self.pc += width;
                }
            },
            Instruction::JmpF { a, b } => {
                let a = self.load_src(a)?;
                let b = self.load_src(b)?;

                if a == 0 {
                    self.pc = usize::try_from(b).map_err(|_| CpuError::NegativeAddress { val: b })?;
                } else {
                    self.pc += width;
                }
            },
            Instruction::Less { a, b, dst } => {
                let a = self.load_src(a)?;
                let b = self.load_src(b)?;

                let v = if a < b { 1 } else { 0 };
                self.store_dst(dst, v)?;

                self.pc += width;
            },
            Instruction::Eq { a, b, dst } => {
                let a = self.load_src(a)?;
                let b = self.load_src(b)?;

                let v = if a == b { 1 } else { 0 };
                self.store_dst(dst, v)?;

                self.pc += width;
            },
            Instruction::Halt => return Ok(Status::Halted),
        }
        Ok(Status::Running)
    }

    fn step(&mut self, dbg: &mut impl Debugger) -> Result<Status, CpuError> {
        let (ins, width) = self.decode()?; // shared borrow ends here

        // `dbg` is not part of `self`, so lending it `&Cpu` is a plain reborrow.
        if let Control::Break = dbg.before_exec(self, &ins) {
            return Ok(Status::Paused); // pc untouched: resuming re-decodes this instruction
        }

        self.execute(ins, width) // fresh mutable borrow
    }

    pub fn run(&mut self, input: &[Word]) -> Result<Vec<Word>, CpuError> {
        self.run_with(input, &mut NoDebug).map(|(output, _)| output)
    }

    /// Like [`run`](Self::run), but reports every instruction to `dbg`.
    ///
    /// Returns the outputs produced and why execution stopped: `Halted`,
    /// `WaitingForInput` (input queue drained) or `Paused` (debugger break).
    /// Calling it again resumes from the current `pc` with any queued input.
    pub fn run_with(
        &mut self,
        input: &[Word],
        dbg: &mut impl Debugger,
    ) -> Result<(Vec<Word>, Status), CpuError> {
        self.input.extend(input);
        let mut output = vec![];

        loop {
            match self.step(dbg)? {
                Status::Running => {}
                Status::Output(v) => output.push(v),
                stop => return Ok((output, stop)),
            }
        }
    }
}
