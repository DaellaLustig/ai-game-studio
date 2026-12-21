#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game2048 {
    pub cells: [[u32; 4]; 4],
    pub score: u32,
    pub won: bool,
    pub game_over: bool,
    random_state: u64,
}

impl Game2048 {
    pub fn new(seed: u64) -> Self {
        let mut game = Self {
            cells: [[0; 4]; 4],
            score: 0,
            won: false,
            game_over: false,
            random_state: seed.max(1),
        };
        game.reset();
        game
    }

    pub fn reset(&mut self) {
        self.cells = [[0; 4]; 4];
        self.score = 0;
        self.won = false;
        self.game_over = false;
        self.spawn_tile();
        self.spawn_tile();
    }

    pub fn slide(&mut self, direction: Direction) -> bool {
        if self.game_over {
            return false;
        }

        let before = self.cells;
        let mut points = 0;
        for line in 0..4 {
            let positions = std::array::from_fn(|offset| match direction {
                Direction::Up => (offset, line),
                Direction::Down => (3 - offset, line),
                Direction::Left => (line, offset),
                Direction::Right => (line, 3 - offset),
            });
            let values = positions.map(|(row, column)| self.cells[row][column]);
            let (merged, gained) = merge_line(values);
            points += gained;
            for (offset, (row, column)) in positions.into_iter().enumerate() {
                self.cells[row][column] = merged[offset];
            }
        }

        if self.cells == before {
            return false;
        }

        self.score += points;
        self.won |= self.cells.iter().flatten().any(|value| *value >= 2048);
        self.spawn_tile();
        self.game_over = !has_moves(&self.cells);
        true
    }

    fn spawn_tile(&mut self) {
        let empty: Vec<(usize, usize)> = self
            .cells
            .iter()
            .enumerate()
            .flat_map(|(row, cells)| {
                cells
                    .iter()
                    .enumerate()
                    .filter_map(move |(column, value)| (*value == 0).then_some((row, column)))
            })
            .collect();
        if empty.is_empty() {
            return;
        }

        self.random_state = self
            .random_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let (row, column) = empty[self.random_state as usize % empty.len()];
        self.cells[row][column] = if self.random_state >> 60 == 0 { 4 } else { 2 };
    }
}

fn merge_line(values: [u32; 4]) -> ([u32; 4], u32) {
    let values: Vec<u32> = values.into_iter().filter(|value| *value != 0).collect();
    let mut output = [0; 4];
    let mut points = 0;
    let mut source = 0;
    let mut target = 0;
    while source < values.len() {
        if source + 1 < values.len() && values[source] == values[source + 1] {
            output[target] = values[source] * 2;
            points += output[target];
            source += 2;
        } else {
            output[target] = values[source];
            source += 1;
        }
        target += 1;
    }
    (output, points)
}

fn has_moves(cells: &[[u32; 4]; 4]) -> bool {
    for row in 0..4 {
        for column in 0..4 {
            if cells[row][column] == 0
                || row + 1 < 4 && cells[row][column] == cells[row + 1][column]
                || column + 1 < 4 && cells[row][column] == cells[row][column + 1]
            {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_tiles_merge_once_per_move() {
        assert_eq!(merge_line([2, 2, 2, 2]), ([4, 4, 0, 0], 8));
    }
}
