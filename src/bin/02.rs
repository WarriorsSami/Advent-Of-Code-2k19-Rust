use advent_of_code::intcode::Cpu;

advent_of_code::solution!(2);

pub fn part_one(input: &str) -> Option<i64> {
    let mut cpu = Cpu::load(input).ok()?;
    cpu.write(1, 12).ok()?;
    cpu.write(2, 2).ok()?;

    cpu.run(&[]).ok()?;

    cpu.read(0).ok()
}

pub fn part_two(input: &str) -> Option<i64> {
    const TARGET: i64 = 200;

    for noun in 0..=99 {
        for verb in 0..=99 {
            let mut cpu = Cpu::load(input).ok()?;
            cpu.write(1, noun).ok()?;
            cpu.write(2, verb).ok()?;

            cpu.run(&[]).ok()?;

            if cpu.read(0).ok()? == TARGET {
                return Some(noun * 100 + verb);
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
