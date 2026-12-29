import sys
def r(p,a,b):
    t=open(p).read(); assert t.count(a)==1,a; open(p,"w").write(t.replace(a,b))
C="crates/windows/src/choice.rs";E="crates/windows/src/ears.rs"
def too():
    r(E,"/// Begins to listen, before","pub(crate) fn last_input_too() -> u64 { last_input() }\npub(crate) fn heard_too() -> u64 { ears().heard.load(SeqCst) }\n/// Begins to listen, before")
def P(what,args): return 'let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("{} '+what+'\\n", std::process::id()'+args+'));'
def asks():
    F="crates/windows/src/front.rs"
    t=open(F).read(); i=t.index("pub(crate) fn ask_for(window: isize)"); j=t.index("{\n",i)+2
    t=t[:j]+"    "+P("ASKS for app {} at {}, {} is in front, called {:?} ago",", desk::app_of(window), ears::tick(), desk::front().map_or(0, desk::app_of), ears::since_called()")+"\n"+t[j:]; open(F,"w").write(t)
def waits():
    r(C,"    *awaited = Some((pid, now + quirks::HEARD));\n","    *awaited = Some((pid, now + quirks::HEARD));\n    let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} WAIT begins, last input {last} heard {}\\n\", std::process::id(), ears::heard_too()));\n")
    r(C,"        *lock(&AWAITED) = Some((pid, clock::now()));\n","        *lock(&AWAITED) = Some((pid, clock::now()));\n        let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} WAIT ends after {:?}\\n\", std::process::id(), clock::now().since(now)));\n"); too()
{"never":lambda:r(C,"    let new = state(|s| s.kept(pid) && s.now != pid && goes(s));\n","    let new = state(|s| s.kept(pid) && s.now != pid && goes(s)) && false;\n"),
 "goes":lambda:r(C," && goes(s));\n"," && (goes(s) || true));\n"),
 "always":lambda:r(E,"    by >= heard && ","    true || by >= heard && "),
 "key":lambda:r(E,"at + u64::from(raw.header.dwType == RIM_TYPEKEYBOARD.0)","at"),
 "clock":lambda:(r(E,"        // Hardly anybody clicks","        { static N: AtomicU64 = AtomicU64::new(0); let now = last_input(); let key = raw.header.dwType == RIM_TYPEKEYBOARD.0; if N.fetch_add(1, SeqCst) < 300 { let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} CLOCK {} message {at} last {now} tick {}\\n\", std::process::id(), if key { \"key\" } else { \"mouse\" }, tick())); }\n        // SAFETY: the type says which of the union it is.\n        if !key && unsafe { raw.data.mouse.Anonymous.Anonymous.usButtonFlags } & 21 != 0 { let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} PRESS {at}\\n\", std::process::id())); } }\n        // Hardly anybody clicks"),waits()),
 "waits":lambda:(waits(),asks()),"asks":lambda:asks(),
 "old":lambda:asks() or r(C,"    *awaited = Some((pid, now + quirks::HEARD));\n","    *awaited = Some((pid, now + quirks::HEARD));\n    let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} WAIT begins, last input {} heard {}\\n\", std::process::id(), ears::last_input_too(), ears::heard_too()));\n") or r(C,"        *lock(&AWAITED) = Some((pid, clock::now()));\n","        *lock(&AWAITED) = Some((pid, clock::now()));\n        let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} WAIT ends\\n\", std::process::id()));\n") or too()}[sys.argv[1]]()
