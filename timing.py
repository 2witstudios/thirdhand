import pathlib
def sub(f,*prs):
    p=pathlib.Path(f);t=p.read_bytes().decode().replace("\r\n","\n")
    for a,b in prs:
        assert t.count(a)==1,(f,a,t.count(a)); t=t.replace(a,b)
    p.write_text(t,encoding="utf8",newline="\n")
T='''pub(crate) fn mark(what: &str) {
    use std::io::Write;
    let us = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros());
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(std::env::temp_dir().join("timing.txt")) {
        let _ = writeln!(f, "{us} {what}");
    }
}
'''
k=pathlib.Path("crates/windows/src/keys.rs");s=k.read_bytes().decode().replace("\r\n","\n")
s=s.replace("struct Keys {",T.replace("pub(crate) ","")+"struct Keys {",1)
a="""        // To ask took a moment.
        if desk::front() != Some(front) {
            return Err(No::Changed);
        }
"""
assert a in s
i=s.index(a)
s=s[:i]+"        let asked = std::time::SystemTime::now();\n"+a+"        let looked = std::time::SystemTime::now();\n"+s[i+len(a):]
b="        return send(&keys);\n"; assert s.count(b)==1
s=s.replace(b,"""        let noted = std::time::SystemTime::now();
        let done = send(&keys);
        let now = std::time::SystemTime::now();
        let ago = |t: std::time::SystemTime| now.duration_since(t).map_or(0, |d| d.as_micros());
        mark(&format!("hands: sent; asked {} looked {} noted {} us before that", ago(asked), ago(looked), ago(noted)));
        return done;
""")
k.write_text(s,encoding="utf8",newline="\n")
sub("crates/windows/tests/form/two.rs",
 ("fn close(window: HWND) {",T.replace("pub(crate) ","")+"\nfn close(window: HWND) {"),
 ("        WM_APP => drop(unsafe { SetForegroundWindow(h) }),","        WM_APP => {\n            mark(\"form: told to come\");\n            // SAFETY: a window of ours.\n            let _ = unsafe { SetForegroundWindow(h) };\n            mark(\"form: came\");\n        }"),
 ("    match key {\n","    if m.message == WM_KEYDOWN {\n        mark(&format!(\"form: key {} in {:?}, waiting {} ms\", m.wParam.0, window.0, unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(m.time)));\n    }\n    match key {\n"),
)
p=pathlib.Path("crates/windows/tests/ours.rs");t=p.read_bytes().decode().replace("\r\n","\n")
a='        assert_eq!(text("Theirs"), "their words", "try {n} of {tries} in {time:?}: {out}");\n'
assert t.count(a)==1
t=t.replace(a,'''        let times = std::env::temp_dir().join("timing.txt");
        if text("Theirs") != "their words" {
            hits += 1;
            println!("HIT try {n} at {at:?}, theirs is {theirs:x}\\n{}", std::fs::read_to_string(&times).unwrap_or_default());
            // SAFETY: windows of the test's form, and the words outlive the call.
            unsafe { SendMessageW(field("Theirs"), WM_SETTEXT, None, Some(LPARAM(w!("their words").as_ptr() as isize))) };
        } else if n % 16 == 9 {
            println!("fine try {n} at {at:?}\\n{}", std::fs::read_to_string(&times).unwrap_or_default());
        }
        let _ = std::fs::remove_file(&times);
''')
t=t.replace("let (mut early, mut late, mut sent) = (Duration::ZERO, time, 0);","let (mut early, mut late, mut sent, mut hits) = (Duration::ZERO, time, 0, 0);")
t=t.replace('''    assert!(sent > 0, "theirs always came too early");''','''    println!("HITS {hits}");\n    assert!(sent > 0, "theirs always came too early");''')
# Closer together around the moment, and more of them.
for a,b in [("let (time, tries) = (at.elapsed(), 60);","let (time, tries) = (at.elapsed(), 104);"),
            ("let around = (n % 16) * Duration::from_millis(2);","let around = (n % 48) * Duration::from_micros(250);"),
            ("saturating_sub(Duration::from_millis(16))","saturating_sub(Duration::from_millis(7))")]:
    assert t.count(a)==1,a
    t=t.replace(a,b)
p.write_text(t,encoding="utf8",newline="\n")
