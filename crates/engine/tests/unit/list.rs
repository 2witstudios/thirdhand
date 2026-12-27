use super::*;

#[test]
fn what_is_in_a_list() {
    static SOME: List = List::new("save, go to checkout, 保存,  ");
    assert_eq!(SOME.all().count(), 3);
    assert!(SOME.is(" save ") && !SOME.is(" save as "));
    assert!(SOME.has(" now go to checkout please ") && SOME.has(" do save "));
    assert!(!SOME.has(" go to ") && !SOME.has(" saved ") && !SOME.has("  "));
    assert!(SOME.has(" 请保存文件 ") && SOME.within("保存") && !SOME.within(" save "));
    assert!(SOME.holds("请保存文件") && SOME.holds("unsaved") && !SOME.holds("sav"));
}
