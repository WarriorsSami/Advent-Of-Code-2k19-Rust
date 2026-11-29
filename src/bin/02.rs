advent_of_code::solution!(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpCode {
    Add,
    Multiply,
    Halt,
}

impl TryFrom<usize> for OpCode {
    type Error = usize;

    fn try_from(v: usize) -> Result<Self, Self::Error> {
        match v {
            1 => Ok(OpCode::Add),
            2 => Ok(OpCode::Multiply),
            99 => Ok(OpCode::Halt),
            v => Err(v),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Instruction {
    Add { a: usize, b: usize, dst: usize },
    Mul { a: usize, b: usize, dst: usize },
    Halt,
}

#[derive(Debug)]
enum CpuError {
    Parse(std::num::ParseIntError),
    OutOfBounds { addr: usize },
    InvalidOpcode { op: usize, pc: usize },
    Overflow { pc: usize },
}

#[derive(Debug, PartialEq, Eq)]
enum Status {
    Running,
    Halted,
}

#[derive(Debug)]
struct Cpu {
    pc: usize,
    memory: Vec<usize>,
}

impl Cpu {
    /// Loader (what the old `fetch` actually did).
    fn load(input: &str) -> Result<Self, CpuError> {
        let memory = input
            .trim()
            .split(',')
            .map(|s| s.trim().parse::<usize>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(CpuError::Parse)?;
        Ok(Self { pc: 0, memory })
    }

    fn read(&self, addr: usize) -> Result<usize, CpuError> {
        self.memory
            .get(addr)
            .copied()
            .ok_or(CpuError::OutOfBounds { addr })
    }

    fn write(&mut self, addr: usize, val: usize) -> Result<(), CpuError> {
        *self
            .memory
            .get_mut(addr)
            .ok_or(CpuError::OutOfBounds { addr })? = val;
        Ok(())
    }

    /// FETCH: word at pc + offset.
    fn fetch(&self, offset: usize) -> Result<usize, CpuError> {
        self.read(self.pc + offset)
    }

    /// DECODE: &self only — no mutation, so no borrow conflicts.
    fn decode(&self) -> Result<Instruction, CpuError> {
        let op_code: Result<OpCode, _> = self.fetch(0)?.try_into();

        match op_code {
            Ok(OpCode::Add) => Ok(Instruction::Add {
                a: self.fetch(1)?,
                b: self.fetch(2)?,
                dst: self.fetch(3)?,
            }),
            Ok(OpCode::Multiply) => Ok(Instruction::Mul {
                a: self.fetch(1)?,
                b: self.fetch(2)?,
                dst: self.fetch(3)?,
            }),
            Ok(OpCode::Halt) => Ok(Instruction::Halt),
            Err(op) => Err(CpuError::InvalidOpcode { op, pc: self.pc }),
        }
    }

    /// EXECUTE: owns PC advancement, so width lives next to semantics.
    fn execute(&mut self, ins: Instruction) -> Result<Status, CpuError> {
        let pc = self.pc;
        match ins {
            Instruction::Add { a, b, dst } => {
                let v = self
                    .read(a)?
                    .checked_add(self.read(b)?)
                    .ok_or(CpuError::Overflow { pc })?;
                self.write(dst, v)?;
                self.pc += 4;
            }
            Instruction::Mul { a, b, dst } => {
                let v = self
                    .read(a)?
                    .checked_mul(self.read(b)?)
                    .ok_or(CpuError::Overflow { pc })?;
                self.write(dst, v)?;
                self.pc += 4;
            }
            Instruction::Halt => return Ok(Status::Halted),
        }
        Ok(Status::Running)
    }

    fn step(&mut self) -> Result<Status, CpuError> {
        let ins = self.decode()?; // shared borrow ends here
        self.execute(ins) // fresh mutable borrow
    }

    fn run(&mut self) -> Result<(), CpuError> {
        while self.step()? == Status::Running {}
        Ok(())
    }
}

pub fn part_one(input: &str) -> Option<usize> {
    let mut cpu = Cpu::load(input).ok()?;
    cpu.write(1, 12).ok()?;
    cpu.write(2, 2).ok()?;

    cpu.run().ok()?;

    cpu.read(0).ok()
}

pub fn part_two(input: &str) -> Option<u64> {
    const TARGET: usize = 200;

    for noun in 0..=99 {
        for verb in 0..=99 {
            let mut cpu = Cpu::load(input).ok()?;
            cpu.write(1, noun).ok()?;
            cpu.write(2, verb).ok()?;

            cpu.run().ok()?;

            if cpu.read(0).ok()? == TARGET {
                return Some(noun as u64 * 100 + verb as u64);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_part_one() {
        let result = part_one(&advent_of_code::template::read_file("examples", DAY));
        assert_eq!(result, Some(200));
    }

    #[test]
    fn test_part_two() {
        let result = part_two(&advent_of_code::template::read_file("examples", DAY));
        assert_eq!(result, Some(3));
    }
}
