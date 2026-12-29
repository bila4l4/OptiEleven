//! Sizes as blocks that fill a rectangle: each one takes as much of it as its part of the whole.

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Which one, and how large it is drawn.
    One { index: usize, width: f64, height: f64 },
    /// `across`: one beside the other. `first`: the part of the first one.
    Two { across: bool, first: f64, parts: Box<[Block; 2]> },
}

/// `None`: there is nothing to draw. The sizes come from the largest to the smallest.
pub fn blocks(sizes: &[u64], width: f64, height: f64) -> Option<Block> {
    let all: Vec<(usize, u64)> =
        sizes.iter().copied().enumerate().filter(|(_, size)| *size > 0).collect();
    (!all.is_empty()).then(|| cut(&all, width, height))
}

/// Always through the long side, where the two halves are most alike: no block is a thread.
fn cut(all: &[(usize, u64)], width: f64, height: f64) -> Block {
    if let [(index, _)] = all {
        return Block::One { index: *index, width, height };
    }
    let whole: u64 = all.iter().map(|(_, size)| size).sum();
    let mut sum = 0;
    let mut best = (1, all[0].1, u64::MAX);
    for (count, (_, size)) in all.iter().enumerate().take(all.len() - 1) {
        sum += size;
        let apart = (whole - sum).abs_diff(sum);
        if apart < best.2 {
            best = (count + 1, sum, apart);
        }
    }
    let (count, sum, _) = best;
    let first = sum as f64 / whole as f64;
    let across = width >= height;
    let (one, two) = if across {
        ((width * first, height), (width * (1.0 - first), height))
    } else {
        ((width, height * first), (width, height * (1.0 - first)))
    };
    let parts = [cut(&all[..count], one.0, one.1), cut(&all[count..], two.0, two.1)];
    Block::Two { across, first, parts: Box::new(parts) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(block: &Block, into: &mut Vec<(usize, f64, f64)>) {
        match block {
            Block::One { index, width, height } => into.push((*index, *width, *height)),
            Block::Two { parts, .. } => parts.iter().for_each(|part| all(part, into)),
        }
    }

    #[test]
    fn each_one_takes_its_part() {
        let sizes = [500, 200, 0, 100, 100, 50, 50];
        let mut found = Vec::new();
        all(&blocks(&sizes, 800.0, 300.0).unwrap(), &mut found);
        found.sort_by_key(|one| one.0);
        assert_eq!(found.iter().map(|one| one.0).collect::<Vec<_>>(), [0, 1, 3, 4, 5, 6]);
        for (index, width, height) in found {
            let part = sizes[index] as f64 / 1000.0;
            assert!((width * height - part * 240_000.0).abs() < 0.01, "{index}");
            assert!(width / height < 6.0 && height / width < 6.0, "{index}: {width} x {height}");
        }
    }

    #[test]
    fn nothing_is_not_drawn() {
        assert_eq!(blocks(&[], 1.0, 1.0), None);
        assert_eq!(blocks(&[0, 0], 1.0, 1.0), None);
    }
}
