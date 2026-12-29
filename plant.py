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
    t=t[:j]+"    "+P("ASKS for app {} at {}, {} is in front, a list {}, choosing {}, called {:?} ago",", desk::app_of(window), ears::tick(), desk::front().map_or(0, desk::app_of), desk::front().is_some_and(desk::is_list), desk::choosing(), ears::since_called()")+"\n"+t[j:]; open(F,"w").write(t)
def waits():
    r(C,"    *awaited = Some((pid, now + quirks::HEARD));\n","    *awaited = Some((pid, now + quirks::HEARD));\n    let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} WAIT begins, last input {last} heard {}\\n\", std::process::id(), ears::heard_too()));\n")
    r(C,"        *lock(&AWAITED) = Some((pid, clock::now()));\n","        *lock(&AWAITED) = Some((pid, clock::now()));\n        let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(\"{} WAIT ends after {:?}\\n\", std::process::id(), clock::now().since(now)));\n"); too()
{"mend":lambda:(r(C,"clicks::under_the_pointer().1 != window {","desk::app_of(clicks::under_the_pointer().1) != pid {"),r("crates/windows/src/clicks.rs","pub(crate) fn under_the_pointer()","pub(crate) fn under_the_pointer()")),
 "nostep":lambda:r(E,"{ most + 16 }","{ most }"),
 "to70":lambda:r(E,"from_millis(63)","from_millis(70)"),
 "late":lambda:r(E,"            if buttons & 21 != 0 {\n","            if buttons & 21 != 0 {\n                std::thread::sleep(std::time::Duration::from_millis(63));\n"),
 "never":lambda:r(C,"    let new = state(|s| s.kept(pid) && s.now != pid && goes(s));\n","    let new = state(|s| s.kept(pid) && s.now != pid && goes(s)) && false;\n"),
 "goes":lambda:r(C," && goes(s));\n"," && (goes(s) || true));\n"),
 "always":lambda:r(E,"    by >= heard && ","    true || by >= heard && "),
 "key":lambda:r(E,"message.min(last) + u64::from(key), SeqCst","{ let _ = key; message.min(last) }, SeqCst"),
 "stamp":lambda:r(E,"message.min(last) + u64::from(key)","{ let _ = last; message + u64::from(key) }"),
 "waits":lambda:(waits(),asks()),"asks":lambda:asks()}[sys.argv[1]]()
