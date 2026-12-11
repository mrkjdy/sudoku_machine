use arrayvec::ArrayVec;

use crate::utility::{element_set::ElementSet, priority_queue::ArrayPriorityQueue};

use super::{
    model::{cell_position, MAX_SIDE},
    CellIndex, Grid, PuzzleRules,
};

type CandidateQueue = ArrayPriorityQueue<ElementSet, { MAX_SIDE * MAX_SIDE }>;
type CandidateChange = (CellIndex, ElementSet);

struct Frame {
    cell: CellIndex,
    candidates: ElementSet,
    remaining: arrayvec::IntoIter<u8, MAX_SIDE>,
    undo_start: usize,
    placed: bool,
}

pub(super) fn visit_solutions<R: PuzzleRules<N>, const N: usize>(
    mut board: Grid<N, N>,
    rules: &R,
    mut visit: impl FnMut(&Grid<N, N>) -> bool,
) {
    let mut queue = initial_queue(&board, rules);
    let mut stack = Vec::with_capacity(queue.len());
    let mut undo = Vec::with_capacity(queue.len());

    if let Some(frame) = next_frame(&mut queue, rules, 0) {
        stack.push(frame);
    } else {
        visit(&board);
        return;
    }

    while let Some(frame) = stack.last_mut() {
        let (row, col) = cell_position::<N>(frame.cell);
        if frame.placed {
            restore_candidates(&mut queue, &mut undo, frame.undo_start);
            board[row][col] = None;
            frame.placed = false;
        }

        let Some(digit) = frame.remaining.next() else {
            queue.insert_unsafe((usize::from(frame.cell), frame.candidates));
            stack.pop();
            continue;
        };

        if !propagate(&mut queue, rules, frame.cell, digit, &mut undo) {
            restore_candidates(&mut queue, &mut undo, frame.undo_start);
            continue;
        }

        board[row][col] = Some(digit);
        frame.placed = true;
        if let Some(next) = next_frame(&mut queue, rules, undo.len()) {
            stack.push(next);
        } else if !visit(&board) {
            return;
        }
    }
}

fn initial_queue<R: PuzzleRules<N>, const N: usize>(
    board: &Grid<N, N>,
    rules: &R,
) -> CandidateQueue {
    let digits = ElementSet::from(1..=N as u8);
    let mut domains = [[digits; N]; N];
    for (index, &value) in board.iter().flatten().enumerate() {
        let Some(digit) = value else { continue };
        let cell = index as CellIndex;
        for peer in rules.affected_cells(cell) {
            let (row, col) = cell_position::<N>(peer);
            domains[row][col] = rules.restrict_candidates(cell, digit, peer, domains[row][col]);
        }
    }

    let mut queue = CandidateQueue::new();
    queue.init_map_none(N * N);
    queue.fill_from_iter_unsafe(
        board
            .iter()
            .flatten()
            .zip(domains.iter().flatten())
            .enumerate()
            .filter_map(|(index, (value, &candidates))| {
                value.is_none().then_some((index, candidates))
            }),
    );
    queue
}

fn next_frame<R: PuzzleRules<N>, const N: usize>(
    queue: &mut CandidateQueue,
    rules: &R,
    undo_start: usize,
) -> Option<Frame> {
    let (index, candidates) = queue.pop()?;
    let cell = index as CellIndex;
    let mut order: ArrayVec<u8, MAX_SIDE> = candidates.iter().collect();

    // Least-constraining value first. Tiny domains use ascending digit order.
    if order.len() > 2 {
        let mut scores = [0u16; MAX_SIDE];
        for peer in rules.affected_cells(cell) {
            if let Some(&previous) = queue.get_priority_unsafe(usize::from(peer)) {
                for &digit in &order {
                    let narrowed = rules.restrict_candidates(cell, digit, peer, previous);
                    scores[usize::from(digit - 1)] += u16::from(previous.len() - narrowed.len());
                }
            }
        }
        order.sort_unstable_by_key(|&digit| (scores[usize::from(digit - 1)], digit));
    }

    Some(Frame {
        cell,
        candidates,
        remaining: order.into_iter(),
        undo_start,
        placed: false,
    })
}

fn propagate<R: PuzzleRules<N>, const N: usize>(
    queue: &mut CandidateQueue,
    rules: &R,
    cell: CellIndex,
    digit: u8,
    undo: &mut Vec<CandidateChange>,
) -> bool {
    for peer in rules.affected_cells(cell) {
        let index = usize::from(peer);
        if let Some(&previous) = queue.get_priority_unsafe(index) {
            let narrowed = rules.restrict_candidates(cell, digit, peer, previous);
            if narrowed.is_empty() {
                return false;
            }
            if narrowed.len() < previous.len() {
                undo.push((peer, previous));
                queue.insert_unsafe((index, narrowed));
            }
        }
    }
    true
}

fn restore_candidates(queue: &mut CandidateQueue, undo: &mut Vec<CandidateChange>, start: usize) {
    for (peer, previous) in undo.drain(start..).rev() {
        queue.insert_unsafe((usize::from(peer), previous));
    }
}
