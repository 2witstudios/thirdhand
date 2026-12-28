import sys
def r(p,a,b):
    t=open(p).read(); assert t.count(a)==1,a; open(p,"w").write(t.replace(a,b))
C="crates/windows/src/choice.rs";E="crates/windows/src/ears.rs"
{"never":lambda:r(C,"    let new = state(|s| s.kept(pid) && s.now != pid && goes(s));\n","    let new = state(|s| s.kept(pid) && s.now != pid && goes(s)) && false;\n"),
 "goes":lambda:r(C," && goes(s));\n"," && (goes(s) || true));\n"),
 "always":lambda:r(E,"    by >= heard && ","    true || by >= heard && "),
 "key":lambda:r(E,"at + u64::from(raw.header.dwType == RIM_TYPEKEYBOARD.0)","at"),
 "clock":lambda:r(E,"        // Hardly anybody clicks","        { static N: AtomicU64 = AtomicU64::new(0); let now = last_input(); if N.fetch_add(1, SeqCst) < 400 { eprintln!(\"CLOCK {} message {at} last {now} tick {}\", if raw.header.dwType == RIM_TYPEKEYBOARD.0 { \"key\" } else { \"mouse\" }, tick()); } }\n        // Hardly anybody clicks")}[sys.argv[1]]()
