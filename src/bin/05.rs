use advent_of_code::intcode::Cpu;
use advent_of_code::intcode::debug::Session;

advent_of_code::solution!(5);

pub fn part_one(input: &str) -> Option<i64> {
    let mut cpu = Cpu::load(input).expect("failed to load the ROM");

    // Trace every instruction and pause on each change to [13], showing
    // old -> new and the instruction that wrote it.
    let output = Session::new(&mut cpu)
        .input([1])
        // .trace()
        // .watch([13])
        .run()
        .expect("failed to execute the program");

    output.last().copied()
}

pub fn part_two(input: &str) -> Option<i64> {
    let mut cpu = Cpu::load(input).expect("failed to load the ROM");

    let output = Session::new(&mut cpu)
        .input([5])
        .trace()
        .run()
        .expect("failed to execute the program");

    output.last().copied()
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
        assert_eq!(result, Some(999));
    }
}
