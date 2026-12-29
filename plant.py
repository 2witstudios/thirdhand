import sys
def r(p,a,b):
    p="crates/windows/src/"+p; t=open(p).read(); assert t.count(a)==1,(p,a); open(p,"w").write(t.replace(a,b))
B="beside.rs"; K="classic.rs"
O="order.rs"
{"mend":lambda:None,
 "nothing-back":lambda:r(O,"    does();\n    if desk","    does();\n    if true || desk"),
 # A window counts as risen too if it lies over the nearest one of another app.
 "other-app":lambda:r(O,"        (is < at(under)?).then_some((window, under))\n","        let theirs = before[..n].iter().rev().find(|w| w.1 != pid && at(w.0).is_some()).and_then(|w| at(w.0));\n        (is < at(under)? || theirs.is_some_and(|t| is < t)).then_some((window, under))\n"),
 "no-came":lambda:r(B,"    let mut beside = lock(&BESIDE);\n    let Some(b) = beside.as_mut().filter(|b| ","    let mut beside = lock(&BESIDE);\n    let Some(b) = beside.as_mut().filter(|b| false && "),
 "no-ask":lambda:r(B,"    if called() || ears::unheard(last) && missed() {","    if (called() || ears::unheard(last) && missed()) && false {"),
 "no-wait":lambda:r(B,"    if called() || ears::unheard(last) && missed() {","    if called() || ears::unheard(last) && missed() && false {"),
 "no-way":lambda:r(B,"map(|(w, since, _)| (w, since, true))","map(|(w, since, _)| (w, since, false))"),
 # They went to the window worked in, and what opens there next sends them to the other one.
 "keeps":lambda:r(B,"            b.theirs = None;\n","            let _ = &b;\n"),
 # A click is posted to a button again, as before.
 "click":lambda:r(K,"    if own && !radio {","    if own && !radio && false {"),
 # It is told of the press and never gets the focus.
 "focus":lambda:r(K,"        return match focus::window(node) {","        return match Ok::<bool, No>(true) {")}[sys.argv[1]]()
