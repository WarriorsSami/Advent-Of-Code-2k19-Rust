use crate::Orientation::{Horizontal, Vertical};
use std::cmp::PartialEq;

advent_of_code::solution!(3);

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct Point {
    x: i32,
    y: i32,
}

impl Point {
    fn apply_step(&self, step: Step) -> Segment {
        let segment = match step.direction {
            Direction::Up => Segment {
                start: *self,
                end: Point {
                    x: self.x,
                    y: self.y + step.distance,
                },
                orientation: Vertical,
                length: step.distance as u32,
            },
            Direction::Down => Segment {
                start: *self,
                end: Point {
                    x: self.x,
                    y: self.y - step.distance,
                },
                orientation: Vertical,
                length: step.distance as u32,
            },
            Direction::Right => Segment {
                start: *self,
                end: Point {
                    x: self.x + step.distance,
                    y: self.y,
                },
                orientation: Horizontal,
                length: step.distance as u32,
            },
            Direction::Left => Segment {
                start: *self,
                end: Point {
                    x: self.x - step.distance,
                    y: self.y,
                },
                orientation: Horizontal,
                length: step.distance as u32,
            },
        };

        segment
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum Orientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Copy, Clone)]
struct Segment {
    start: Point,
    end: Point,
    orientation: Orientation,
    length: u32,
}

impl Segment {
    fn min(&self) -> Point {
        Point {
            x: self.start.x.min(self.end.x),
            y: self.start.y.min(self.end.y),
        }
    }

    fn max(&self) -> Point {
        Point {
            x: self.start.x.max(self.end.x),
            y: self.start.y.max(self.end.y),
        }
    }

    fn dist(&self, other: &Point) -> u32 {
        if self.orientation == Horizontal {
            (self.start.x - other.x).abs() as u32
        } else {
            (self.start.y - other.y).abs() as u32
        }
    }

    fn intersection(&self, other: &Segment) -> Option<Point> {
        if self.orientation == other.orientation {
            return None;
        }

        if self.orientation == Horizontal {
            if self.min().x <= other.start.x
                && other.start.x <= self.max().x
                && other.min().y <= self.start.y
                && self.start.y <= other.max().y
            {
                Some(Point {
                    x: other.start.x,
                    y: self.start.y,
                })
            } else {
                None
            }
        } else {
            if other.min().x <= self.start.x
                && self.start.x <= other.max().x
                && self.min().y <= other.start.y
                && other.start.y <= self.max().y
            {
                Some(Point {
                    x: self.start.x,
                    y: other.start.y,
                })
            } else {
                None
            }
        }
    }
}

#[derive(Debug, Copy, Clone)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl From<char> for Direction {
    fn from(c: char) -> Self {
        match c {
            'U' => Direction::Up,
            'D' => Direction::Down,
            'L' => Direction::Left,
            'R' => Direction::Right,
            _ => unreachable!(),
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct Step {
    direction: Direction,
    distance: i32,
}

fn split_first_char(s: &str) -> Option<(char, &str)> {
    let mut it = s.chars();
    it.next().map(|c| (c, it.as_str()))
}

impl Step {
    fn parse(s: &str) -> Option<Step> {
        let (direction, distance) = split_first_char(s)?;

        Some(Step {
            direction: direction.into(),
            distance: distance.parse().ok()?,
        })
    }
}

fn parse_wires(input: &str) -> Vec<Vec<Segment>> {
    let raw_wires = input
        .lines()
        .map(|l| {
            l.split(',')
                .filter_map(|s| Step::parse(s))
                .collect::<Vec<Step>>()
        })
        .collect::<Vec<_>>();

    let wires = raw_wires
        .iter()
        .map(|w| {
            w.iter()
                .fold(
                    (Point { x: 0, y: 0 }, vec![]),
                    |(start, mut segments), step| {
                        let segment = start.apply_step(*step);
                        let end = segment.end;
                        segments.push(segment);

                        (end, segments)
                    },
                )
                .1
        })
        .collect::<Vec<_>>();

    wires
}

pub fn part_one(input: &str) -> Option<i32> {
    let wires = parse_wires(input);
    let [w1, w2] = wires.as_slice() else {
        return None;
    };
    let intersections = w1
        .iter()
        .flat_map(|s1| w2.iter().filter_map(|s2| s1.intersection(s2)))
        .filter(|&p| p != Point { x: 0, y: 0 })
        .collect::<Vec<Point>>();

    let closest = intersections.iter().map(|p| p.x.abs() + p.y.abs()).min();

    closest
}

fn pref_sum(v: Vec<u32>) -> Vec<u32> {
    v.iter().fold(vec![0], |mut acc, x| {
        acc.push(acc.last().unwrap_or(&0) + x);
        acc
    })
}

pub fn part_two(input: &str) -> Option<i32> {
    let wires = parse_wires(input);
    let [w1, w2] = wires.as_slice() else {
        return None;
    };

    let (pref_sum_w1, pref_sum_w2) = (
        pref_sum(w1.iter().map(|p| p.length).collect()),
        pref_sum(w2.iter().map(|p| p.length).collect()),
    );

    let closest = w1
        .iter()
        .enumerate()
        .flat_map(|(index1, s1)| {
            w2.iter()
                .enumerate()
                .filter_map(|(index2, s2)| {
                    let intersection = s1.intersection(s2);
                    if let Some(ref p) = intersection {
                        Some(pref_sum_w1[index1] + pref_sum_w2[index2] + s1.dist(p) + s2.dist(p))
                    } else {
                        None
                    }
                })
                .collect::<Vec<u32>>()
        })
        .filter(|d| *d != 0)
        .min();

    closest.map(|p| p as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_part_one() {
        let result = part_one(&advent_of_code::template::read_file("examples", DAY));
        assert_eq!(result, Some(6));
    }

    #[test]
    fn test_part_two() {
        let result = part_two(&advent_of_code::template::read_file("examples", DAY));
        assert_eq!(result, Some(30));
    }
}
