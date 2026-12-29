import sys
P="crates/windows/src/order.rs"; t=open(P).read()
def r(a,b):
    global t; assert t.count(a)==1,a; t=t.replace(a,b)
R="    before.iter().enumerate().filter(|(_, w)| w.1 == pid).filter_map(rose).collect()\n"
{"mend":lambda:None,
 "nothing":lambda:r("    does();\n    if desk","    does();\n    if true || desk"),
 "no-owner":lambda:r("(over(&under) || above().find(|w| w.1 != pid).as_ref().is_some_and(over))","over(&under)"),
 # What 2448475c did: whose neighbour is another one.
 "neighbour":lambda:r(R,"    let _ = rose;\n    before.windows(2).filter(|two| two[1].1 == pid).map(|two| (two[1].0, two[0].0)).filter(|two| !now.windows(2).any(|n| (n[1], n[0]) == *two)).collect()\n")}[sys.argv[1]]()
open(P,"w").write(t)
