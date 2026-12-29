"""Puts one fault in. Measuring only."""
import sys
def r(p,a,b):
    p="crates/windows/src/"+p; t=open(p,encoding="utf8").read(); assert t.count(a)==1,(p,a,t.count(a)); open(p,"w",encoding="utf8",newline="\n").write(t.replace(a,b))
ALL={"mend":lambda:None,
 "no-limit":lambda:r("focus.rs","held.set(boxes::waited(app, until, moves).is_none());","let _ = (boxes::waited::<()>, until);\n        moves();"),
 "no-button":lambda:r("classic.rs","if !desk::usable(node.window) {","if false {"),
 "no-window":lambda:r("classic.rs","if !desk::usable(desk::root(node.window)) {","if false {"),
 "no-drawn":lambda:r("classic.rs","![BS_AUTORADIOBUTTON, BS_OWNERDRAW].contains(&kind)","kind != BS_AUTORADIOBUTTON"),
 "no-minimised":lambda:r("beside.rs"," && !drawn::folded(theirs)"," && (true || drawn::folded(theirs))"),
 "no-whose":lambda:r("beside.rs","front::known().theirs == Some(app.into()) &&","(true || front::known().theirs == Some(app.into())) &&"),
 "no-preview":lambda:r("choice.rs","if desk::is_launcher(window) { 0 } else { window }","if false { 0 } else { window }"),
 "no-dialog":lambda:r("beside.rs","claim::number(last) == claim::number(window)","last == window || claim::number(last) == 0")}
ALL[sys.argv[1]]()
