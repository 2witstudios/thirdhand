"""Each fault alone (or the two that hold the same door), and the test that has to go red with it."""
import pathlib, subprocess, sys
R=pathlib.Path("crates/windows/src")
LAST=('''        s.sure(front)?;
        // To ask took a moment. A window that the app is only just bringing forward isn't in front yet and would get the key,
        // so first it has to be done with that. It may have moved its cursor by then too.
        if !desk::answers(front, until) {
            return Err(No::Hung);
        }
        let cursor = bar::may(s, front, until)?;
        if s.focus(windows) != judged {
            return Err(No::Changed);
        }
''','''        let cursor = None;
        std::thread::park_timeout(std::time::Duration::from_millis(5));
''')
FREE=("session.rs","if told { self.cursor(&windows, w) }","if told && w == 0 { self.cursor(&windows, w) }")
P=[
 ("what the person did since doesn't count",[("../../engine/src/claims.rs","since.is_some_and(|at| !person(Some(w), at))","since.is_some() && { let _ = &person; true }")],["first::not_once_the_person_was_there_since"]),
 ("any window counts as the one shown",[("claim.rs","shown.is_some_and(|(_, w, title, had)| *w == window && *had == up && *title == desk::title(window))","{ let _ = (shown, up); true }")],["first::not_into_another_window_than_the_one_shown"]),
 ("nothing goes first",[("lib.rs","session.first = permit.first();","session.first = None;")],["first::it_goes_to_the_window_the_agent_was_shown"]),
]
check="--check" in sys.argv; bad=[]
# Nothing is written before every edit is known to fit, and all is put back whatever happens.
import atexit
WHOLE={f:f.read_bytes() for f in R.glob("*.rs")}; atexit.register(lambda: [f.write_bytes(x) for f,x in WHOLE.items() if f.read_bytes()!=x])
for name,edits,tests in P:
    ts={}
    for f,a,b in edits:
        t=ts.get(f) or (R/f).read_bytes().decode().replace("\r\n","\n"); assert t.count(a)==1,(name,f,a,t.count(a)); ts[f]=t.replace(a,b)
for name,edits,tests in P:
    was={f:(R/f).read_bytes() for f,_,_ in edits}
    for f,a,b in edits:
        t=(R/f).read_bytes().decode().replace("\r\n","\n"); assert t.count(a)==1,(name,f,a,t.count(a)); (R/f).write_bytes(t.replace(a,b).encode())
    if check: r=subprocess.run(["cargo","--offline","--locked","check","-q","-p","windows-hands"],capture_output=True,text=True); print(name,r.returncode,r.stderr if r.returncode else "")
    else:
        b=subprocess.run(["cargo","build","-q","--locked","-p","windows-hands","--test","ours"]); print("=====",name,b.returncode,flush=True)
        for test in tests:
            with open("said.txt","wb") as to: r=subprocess.run(["cargo","test","-q","-p","windows-hands","--locked","--test","ours","--","--ignored","--exact",test],stdout=to,stderr=to,timeout=200)
            out=pathlib.Path("said.txt").read_text("utf8","replace"); red=r.returncode!=0 and "panicked at crates\\windows\\tests" in out; print("red  " if red else "GREEN",name,"|",test,flush=True); print("\n".join(l for l in out.splitlines() if "left:" in l or "right:" in l or "panicked" in l or (" in " in l and "their" in l or "to theirs" in l))[:900],flush=True)
            red or bad.append(name)
    for f,x in was.items(): (R/f).write_bytes(x)
print(len(bad),"stayed green",bad); sys.exit(bool(bad))
