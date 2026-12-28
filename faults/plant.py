import sys
F={
 # What they open isn't noted.
 "unnoted":("front.rs","        state(|s| s.lent.opened(window, false));\n        return true;","        return true;"),
 # It goes by the clock even if it is known how they left it.
 "clock":("front.rs","if left.is_some() { Duration::MAX } else { ears::since_called() }","ears::since_called()"),
 # That nothing is in front says nothing.
 "opening":("choice.rs","    let opening = desk::front().is_none();\n","    let opening = false;\n"),
 # Heard, the Windows key doesn't count.
 "heard":("choice.rs","    if windows {\n","    if false {\n"),
 # A late second try goes on.
 "late":("front.rs","if !is_front(front) {\n            return;","if false {\n            return;"),
 # Only what the record has counts as lent.
 "record":("choice.rs","(app == lent.pid || Some(u64::from(app)) == before)","(Some(u64::from(app)) == before)"),
 # What was open before the front is given back isn't looked at.
 "seen":("choice.rs","is_coming() || state(|s| s.lent.seen.is_some()) || desk","is_coming() || desk"),
 # A click on the taskbar counts only once the taskbar is in front.
 "click":("choice.rs","state(|s| s.lent.opened(window, true));","let _ = window;"),
}
name=sys.argv[1]
if name!="none":
    f,a,b=F[name]; p="crates/windows/src/"+f; s=open(p,encoding="utf-8",newline="").read()
    nl="\r\n" if "\r\n" in s else "\n"; a,b=a.replace("\n",nl),b.replace("\n",nl)
    assert s.count(a)==1,(name,s.count(a)); open(p,"w",encoding="utf-8",newline="").write(s.replace(a,b))
