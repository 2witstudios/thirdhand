use super::*;

#[test]
fn it_never_comes_up_under_the_pointer() {
    let screen = CGRect::new(CGPoint::ZERO, CGSize::new(1024.0, 700.0));
    let middle = CGRect::new(CGPoint::new(272.0, 350.0), CGSize::new(480.0, 200.0));
    for (x, y) in (0..1024u16).step_by(8).flat_map(|x| (0..700u16).step_by(7).map(move |y| (x, y))) {
        let pointer = CGPoint::new(x.into(), y.into());
        let r = beside(pointer, middle, &screen);
        assert!(!inside(&r, pointer), "{x}, {y}: {r:?}");
        assert!(meets(&r, &screen) && r.origin.x >= 0.0 && r.origin.y >= 0.0, "{r:?}");
        assert!(r.origin.x + 480.0 <= 1024.0 && r.origin.y + 200.0 <= 700.0, "{r:?}");
    }
    assert_eq!(beside(CGPoint::new(10.0, 10.0), middle, &screen), middle);
}
