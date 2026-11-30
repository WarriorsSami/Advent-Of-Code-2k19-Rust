use advent_of_code::intcode::Cpu;

advent_of_code::solution!(5);

pub fn part_one(input: &str) -> Option<i64> {
    let rom = input;
    let mut cpu = Cpu::load(rom).expect("failed to load the ROM");

    let output = cpu.run(&[1]).expect("failed to execute the program");

    output.last().copied()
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
