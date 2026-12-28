"""For a trial only: the stage runs just the tests whose name has THIRDHAND_ONLY in it, and says what lies under a click."""
import re
stage, lay = "crates/mac/tests/mac/stage.rs", "crates/mac/tests/mac/lay.rs"
s = open(stage).read()
old = "ALL.iter().enumerate().filter(|(n, (name, test))| {"
assert s.count(old) == 1
s = s.replace(old, 'ALL.iter().enumerate().filter(|(_, (name, _))| std::env::var("THIRDHAND_ONLY").is_ok_and(|o| name.contains(&o))).filter(|(n, (name, test))| {')
s, n = re.subn(r"^fn click\((\w+): CGPoint\) \{\n", lambda m: m[0] + f"    lay::lay_at({m[1]});\n", s, flags=re.M)
assert n == 1
s = s.replace("mod form;\n", "mod form;\nmod lay;\n", 1)
open(stage, "w").write(s)
s = '''use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowBounds,
    kCGWindowLayer, kCGWindowOwnerPID,
};

pub(crate) fn lay_at(p: CGPoint) {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: as above.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: as above.
    let (layer, owner, bounds) = unsafe { (kCGWindowLayer, kCGWindowOwnerPID, kCGWindowBounds) };
    println!("LAY a click at {:.0}, {:.0}; from the front:", p.x, p.y);
    for w in all.iter() {
        let number = |key| w.get(key).unwrap().downcast_ref::<CFNumber>().unwrap().as_i64().unwrap();
        let mut r = CGRect::default();
        // SAFETY: as above.
        let known = unsafe { CGRectMakeWithDictionaryRepresentation(w.get(bounds).unwrap().downcast_ref(), &raw mut r) };
        if known && number(layer) == 0 {
            let (o, s) = (r.origin, r.size);
            let holds = p.x >= o.x && p.y >= o.y && p.x < o.x + s.width && p.y < o.y + s.height;
            println!("LAY   pid {} x {:.0}..{:.0} y {:.0}..{:.0}{}", number(owner), o.x, o.x + s.width, o.y, o.y + s.height, if holds { "  <- under the click" } else { "" });
        }
    }
}
'''
open(lay, "w").write(s)
