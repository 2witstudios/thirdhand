use std::cell::Cell;

use super::*;

#[test]
fn each_combination_does_its_own() {
    let (mut table, count) = (Table::default(), Rc::new(Cell::new([0, 0])));
    let adds = |which: usize| {
        let count = Rc::clone(&count);
        Rc::new(move || {
            let mut now = count.get();
            now[which] += 1;
            count.set(now);
        })
    };
    let (one, two) = (table.add(adds(0)), table.add(adds(1)));
    table.of(HotKeyId(OURS, two)).unwrap()();
    assert_eq!(count.get(), [0, 1]);
    table.of(HotKeyId(OURS, one)).unwrap()();
    assert_eq!(count.get(), [1, 1]);
    assert!(table.of(HotKeyId(OURS, 9)).is_none() && table.of(HotKeyId(7, one)).is_none());
    table.does.retain(|(number, _)| *number != one);
    assert!(table.add(adds(0)) > two, "a number never comes to mean something else");
}
