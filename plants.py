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
FREE=("claim.rs","if told { self.cursor(&windows, w) }","if told && w == 0 { self.cursor(&windows, w) }")
P=[
 ("the person's clicks and keys aren't told",[("claim.rs",' = |window: Option<u64>, since| used_after(pid, window, born, since);',' = |window: Option<u64>, since| false && used_after(pid, window, born, since);')],["no_key_after_they_typed_in_the_agents_window","no_key_into_a_dialog_they_opened"]),
 ("the windows there were aren't told, a front is a use",[("claim.rs",'Claim::new(clock::now(), desk::open()?)','Claim::new(clock::now(), desk::open().map(|_| BTreeSet::new())?)'),("act.rs",'        // To ask for the front closes','        s.facts.used(Some(claim::number(windows[0].handle)), None, clock::now(), (windows[0].handle, Default::default(), true));\n        // To ask for the front closes')],["no_key_after_only_coming_to_the_front"]),
 ("from behind the front is taken",[("keys.rs",'    s.sure(window)?;\n    let Some(node)','    let Some(node)')],["no_front_is_taken_for_a_key_that_may_not_go"]),
 ("not asked again right before, and 5 ms go by",[("keys.rs",*LAST),("keys.rs","    if !there() {\n        return Err(No::Changed);\n    }\n","    let _ = there;\n"),("keys.rs","    if (at.is_some() || s.in_front()) && s.focus(windows) != judged {\n        return Err(No::Changed);\n    }\n","    let _ = (s.focus(windows), judged);\n")],["no_key_into_theirs_that_comes_in_between"]),
 ("the windows there were aren't told, nor that one was closed, nor the cursor",[("claim.rs",'Claim::new(clock::now(), desk::open()?)','Claim::new(clock::now(), desk::open().map(|_| BTreeSet::new())?)'),("keys.rs",'let closes = keys.ctrl && [VK_W, VK_F4].contains(&keys.key);','let closes = false;'),("claim.rs",'if *whose == agent { claim.closed() } else { claim.shut(window as u64) }','let _ = (&claim, whose, agent, window);'),FREE],["no_key_after_the_agents_window_was_closed","no_key_after_a_click_closed_the_agents_window"]),
 ("a start doesn't tell which windows there were, nor where the cursor is",[("lib.rs",'facts.opens(before.clone());','facts.opens(before.clone().map(|_| std::collections::BTreeSet::new()));'),("claim.rs",'Claim::new(clock::now(), desk::open()?)','Claim::new(clock::now(), desk::open().map(|_| BTreeSet::new())?)'),FREE],["no_key_for_an_app_that_ran_before_it_was_started"]),
 ("the cursor isn't told",[FREE],["no_key_into_a_text_that_a_new_start_brought_back"]),
 ("a window that has the cursor itself counts as one without a text",[("cursor.rs","            return Cursor::Unknown;","            return Cursor::Free;")],["drawn::return_first_doesnt_send_a_draft_that_a_start_brought_back"]),
 ("a window that was there counts as new, and a front is a use",[("act.rs",'        // To ask for the front closes','        s.facts.used(Some(claim::number(windows[0].handle)), None, clock::now(), (windows[0].handle, Default::default(), true));\n        // To ask for the front closes'),("claim.rs",'Claim::new(clock::now(), desk::open()?)','Claim::new(clock::now(), desk::open().map(|_| BTreeSet::new())?)'),("claim.rs",' = |window: Option<u64>, since| used_after(pid, window, born, since);',' = |window: Option<u64>, since| false && used_after(pid, window, born, since);'),("cursor.rs","            return Cursor::Unknown;","            return Cursor::Free;")],["drawn::return_first_doesnt_send_a_draft_that_was_there"]),
 ("a letter goes without a control",[("keys.rs","if at.is_none() && chord.puts() {","if false {"),("keys.rs","if chord.puts() && !at.is_some_and(|c| c.role.acts()) {","if false && chord.puts() && at.is_none() {")],["drawn::the_hands_send_no_text_without_a_control"]),
 ("what was told where it is no control is forgotten",[("keys.rs",".or(s.told)",".or(None)")],["cursor::a_command_goes_where_what_has_the_cursor_isnt_shown"]),
 ("what isn't told from behind is taken for untold in front",[("claim.rs","else { Cursor::Free };","else { Cursor::Unknown };")],["a_key_from_behind_goes_first_in_an_app_the_agent_started"]),
 ("one that is hidden stays the agent's",[("claim.rs",'open.contains(&(window as u64)) && stayed(window)','open.contains(&(window as u64))'),("claim.rs",'            open.iter().filter(|w| !stayed(**w as isize)).for_each(|w| claim.shut(*w));\n','')],["no_key_into_the_agents_window_once_they_opened_it_again"]),
 ("that one was hidden isn't heard",[("claim.rs",'desk::seen(window) && !hid(window as u64)','desk::seen(window) && (true || hid(0))')],["no_key_into_the_agents_window_once_they_opened_it_again"]),
 ("hidden windows aren't told",[("desk.rs",'every()?.into_iter().map(|w| w as u64).collect()','windows().into_iter().map(|w| w.handle as u64).collect()')],["no_key_into_their_window_that_was_hidden"]),
 ("a menu isn't asked about",[("menus.rs",'    s.sure_of_item(bar.window)?;\n','')],["no_command_while_their_window_is_in_front","no_command_into_their_minimised_window"]),
 ("a key that went astray isn't told",[("keys.rs","        ears::tell(pid, What::KeyAstray);\n","        let _ = (pid, What::KeyAstray);\n")],["astray::a_key_that_went_astray_is_told_at_once"]),
 ("it is told only after the answer",[("keys.rs","        ears::tell(pid, What::KeyAstray);\n","        std::thread::spawn(move || { std::thread::park_timeout(std::time::Duration::from_secs(6)); ears::tell(pid, What::KeyAstray) });\n")],["astray::a_key_that_went_astray_is_told_at_once"]),
 ("behind, the app's first window comes in front",[("session.rs",'windows.sort_by_key(|w| Some(w.handle) != last);','let _ = last;')],["after_a_key_that_needs_the_front_all_lies_as_before"]),
]
P=[
 ("one they opened from another app gets a key",[("claim.rs","if theirs && !alone && claim.wants_cursor(window) {","if theirs && !alone && claim.wants_cursor(window) && false {")],["no_key_into_a_window_they_opened_from_another_app"]),
 ("no item counts as one beside the cursor",[("lib.rs","session.spares = permit.beside_cursor();","session.spares = false;")],["items::an_item_beside_the_cursor_goes_to_the_agents_window_while_theirs_is_in_front"]),
 ("the menu is the one of the window in front",[("session.rs","!self.in_front() || focus::is_elsewhere(*w)","!self.in_front() || focus::is_elsewhere(*w) && false")],["items::an_item_beside_the_cursor_goes_to_the_agents_window_while_theirs_is_in_front"]),
 ("every item counts as one beside the cursor",[("lib.rs","session.spares = permit.beside_cursor();","session.spares = true;")],["no_command_while_their_window_is_in_front"]),
]+P
P=[p for p in P if p[0]=="the menu is the one of the window in front"]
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
            with open("said.txt","wb") as to: r=subprocess.run(["cargo","test","-q","-p","windows-hands","--locked","--test","ours","--","--ignored","--exact","--nocapture",test],stdout=to,stderr=to,timeout=200)
            out=pathlib.Path("said.txt").read_text("utf8","replace"); red=r.returncode!=0 and "panicked at crates\\windows\\tests" in out; print("red  " if red else "GREEN",name,"|",test,flush=True); print("\n".join(l for l in out.splitlines() if "left:" in l or "right:" in l or "panicked" in l or (" in " in l and "their" in l or "to theirs" in l))[:900],flush=True)
            red or (bad.append(name), print(out[-2500:],flush=True))
    for f,x in was.items(): (R/f).write_bytes(x)
print(len(bad),"stayed green",bad); sys.exit(bool(bad))
