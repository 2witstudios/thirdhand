use super::*;

#[test]
fn a_click_is_in_the_first_window_at_its_place() {
    let r = |x, wide| CGRect::new(CGPoint::new(x, 0.0), objc2_core_foundation::CGSize::new(wide, 100.0));
    let lying = Lying { of_the_dock: 1, all: vec![(7, r(100.0, 50.0), 1), (8, r(0.0, 200.0), 2)] };
    let whose = [99.0, 100.0, 149.0, 150.0, 200.0].map(|x| lying.whose(CGPoint::new(x, 50.0)));
    assert_eq!(whose, [Some(8), Some(7), Some(7), Some(8), None]);
}

/// The borrowed app, and the one in front.
const LENT: i32 = 1;
const FRONT: i32 = 7;

/// What macOS does then, as measured.
fn done(step: Step, all: &mut Vec<Window>) {
    match step {
        // They keep their order: this sort is a stable one.
        Step::All => all.sort_by_key(|w| w.pid != FRONT),
        Step::Raise(w) => {
            all.retain(|a| *a != w);
            let under = all.iter().position(|a| a.pid == FRONT).map_or(all.len(), |top| top + 1);
            all.insert(if w.pid == FRONT { 0 } else { under }, w);
        }
    }
}

fn every_order(of: &[Window]) -> Vec<Vec<Window>> {
    if of.is_empty() {
        return vec![Vec::new()];
    }
    let others = |w: &Window| every_order(&of.iter().copied().filter(|o| o != w).collect::<Vec<_>>());
    of.iter().flat_map(|w| others(w).into_iter().map(|o| [vec![*w], o].concat())).collect()
}

#[test]
fn the_windows_get_the_order_back_that_they_had() {
    let windows = [(1, FRONT), (2, FRONT), (3, FRONT), (4, 8), (5, 9)].map(|(id, pid)| Window { id, pid });
    let lent = Window { id: 6, pid: LENT };
    // Of the app in front, the top window is the top one of all.
    for lay in every_order(&windows).into_iter().filter(|lay| lay[0].pid == FRONT) {
        // The front is back, which raised that one alone.
        let mut now = [&lay[..1], &[lent], &lay[1..]].concat();
        for (step, placed) in steps(&lay, FRONT) {
            assert!(
                !matches!(step, Step::Raise(w) if w.pid == FRONT && w != lay[0]),
                "it would have the keys"
            );
            done(step, &mut now);
            let over = now.iter().take_while(|w| **w != lent).filter(|w| placed.contains(w));
            assert!(over.eq(&placed), "{step:?} for {lay:?}");
        }
        assert_eq!(now.last(), Some(&lent), "nothing of the person's is under it");
        // Those of the app in front, but for the top one, lie together, or something lay between them.
        let whose: Vec<bool> = lay[1..].iter().map(|w| w.pid == FRONT).collect();
        let together = whose.iter().skip_while(|own| !**own).skip_while(|own| **own).all(|own| !*own);
        assert_eq!(now[..5] == lay[..], together, "{lay:?}");
    }
}

#[test]
fn an_order_holds_for_the_next_lending_only_if_the_person_did_nothing_since() {
    let at = |s| Moment(Duration::from_secs(s));
    let [a, b] = [1, 2].map(|id| Window { id, pid: 8 });
    let lies = |o: &Option<Order>| o.as_ref().map(|o| o.over.clone());
    let mut order = None;
    noted(&mut order, 3, at(100), Duration::from_secs(50), || vec![a, b]);
    // Lent again before all were back.
    noted(&mut order, 3, at(101), Duration::from_secs(51), || vec![b, a]);
    assert_eq!(lies(&order), Some(vec![a, b]));
    // They clicked half a second ago, so it may be they who put them so.
    noted(&mut order, 3, at(102), Duration::from_millis(500), || vec![b, a]);
    assert_eq!(lies(&order), Some(vec![b, a]));
}

#[test]
fn without_a_window_in_front_each_goes_over_the_next() {
    let lay = [(2, 8), (3, 8), (4, 9)].map(|(id, pid)| Window { id, pid });
    let order: Vec<_> = steps(&lay, FRONT).into_iter().map(|(s, _)| s).collect();
    assert_eq!(order, [lay[2], lay[1], lay[0]].map(Step::Raise));
    assert!(steps(&[], FRONT).is_empty());
}
