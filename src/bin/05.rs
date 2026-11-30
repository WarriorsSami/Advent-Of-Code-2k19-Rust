use advent_of_code::intcode::debug::{Breakpoints, Tracer};
use advent_of_code::intcode::{Cpu, Status};

advent_of_code::solution!(5);

pub fn part_one(input: &str) -> Option<i64> {
    const WATCH: usize = 13;

    let mut cpu = Cpu::load(input).expect("failed to load the ROM");

    // Pause before every instruction that touches [13] in the example program,
    // and trace each instruction as it actually executes.
    let mut dbg = (Breakpoints::new([0, 2, 6, 10]), Tracer);
    let mut outputs = vec![];
    let mut feed: &[i64] = &[-7];

    loop {
        let (out, stop) = cpu
            .run_with(feed, &mut dbg)
            .expect("failed to execute the program");
        feed = &[]; // the input now sits in the Cpu's queue
        outputs.extend(out);

        if stop != Status::Paused {
            break;
        }

        let value = cpu.read(WATCH).expect("failed to read data");
        eprintln!("      [{WATCH}] = {value}");
    }

    outputs.last().copied()
}

pub fn part_two(input: &str) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_part_one() {
        let result = part_one(&advent_of_code::template::read_file("examples", DAY));
        assert_eq!(result, Some(-4));
    }

    #[test]
    fn test_part_two() {
        let result = part_two(&advent_of_code::template::read_file("examples", DAY));
        assert_eq!(result, None);
    }
}
