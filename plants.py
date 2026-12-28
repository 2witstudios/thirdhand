"""Each fault alone (or the two that hold the same door), and the test that has to go red with it."""
import pathlib, subprocess, sys
R=pathlib.Path("crates/windows/src")
LAST=('''        s.sure(front)?;
        // To ask took a moment.
        if desk::front() != Some(front) {
            return Err(No::Changed);
        }
''','')
FREE=("session.rs",'|| self.cursor(&windows, w)','|| if w == 0 { self.cursor(&windows, w) } else { Cursor::Free }')
P=[
 ("the person's clicks and keys aren't told",[("claim.rs",'ears::used_after(pid, window, since);','false && ears::used_after(pid, window, since);')],["no_key_after_they_typed_in_the_agents_window","no_key_into_a_dialog_they_opened"]),
 ("the windows there were aren't told, a front is a use",[("claim.rs",'Claim::new(clock::now(), desk::open())','Claim::new(clock::now(), BTreeSet::new())'),("act.rs",'        // To ask for the front closes','        s.facts.used(claim::number(windows[0].handle), clock::now(), (windows[0].handle, 0, true));\n        // To ask for the front closes')],["no_key_after_only_coming_to_the_front"]),
 ("from behind the front is taken",[("keys.rs",'let node = s.nodes.get(&at.ok_or(No::Cannot(ELSEWHERE))?.id).cloned();','let node = at.and_then(|c| s.nodes.get(&c.id)).cloned();')],["no_key_from_behind_that_nobody_can_place"]),
 ("not asked again right before",[("keys.rs",*LAST)],["no_key_into_theirs_that_comes_in_between"]),
 ("the windows there were aren't told, nor that one was closed, nor the cursor",[("claim.rs",'Claim::new(clock::now(), desk::open())','Claim::new(clock::now(), BTreeSet::new())'),("keys.rs",'let closes = keys.ctrl && [VK_W, VK_F4].contains(&keys.key);','let closes = false;'),("claim.rs",'self.claims.get_mut(&agent).into_iter().for_each(Claim::closed);','let _ = agent;'),FREE],["no_key_after_the_agents_window_was_closed","no_key_after_a_click_closed_the_agents_window"]),
 ("a start doesn't tell which windows there were, nor where the cursor is",[("lib.rs",'facts.opens(before.clone());','facts.opens(std::collections::BTreeSet::new());'),("claim.rs",'Claim::new(clock::now(), desk::open())','Claim::new(clock::now(), BTreeSet::new())'),FREE],["no_key_for_an_app_that_ran_before_it_was_started"]),
 ("the cursor isn't told",[FREE],["no_key_into_a_text_that_a_new_start_brought_back"]),
 ("a menu isn't asked about",[("menus.rs",'    s.sure(bar.window)?;\n','')],["no_command_while_their_window_is_in_front","no_command_into_their_minimised_window"]),
 ("behind, the app's first window comes in front",[("session.rs",'windows.sort_by_key(|w| Some(w.handle) != last);','let _ = last;')],["after_a_key_that_needs_the_front_all_lies_as_before"]),
]
check="--check" in sys.argv; bad=[]
for name,edits,tests in P:
    was={f:(R/f).read_bytes() for f,_,_ in edits}
    for f,a,b in edits:
        t=(R/f).read_bytes().decode().replace("\r\n","\n"); assert t.count(a)==1,(name,f,a,t.count(a)); (R/f).write_bytes(t.replace(a,b).encode())
    if check: r=subprocess.run(["cargo","--offline","--locked","check","-q","-p","windows-hands"],capture_output=True,text=True); print(name,r.returncode,r.stderr if r.returncode else "")
    else:
        b=subprocess.run(["cargo","build","-q","--locked","-p","windows-hands","--test","ours"]); print("=====",name,b.returncode,flush=True)
        for test in tests:
            r=subprocess.run(["cargo","test","-q","-p","windows-hands","--locked","--test","ours","--","--ignored","--exact",test],capture_output=True,text=True,timeout=200)
            out=r.stdout+r.stderr; red=r.returncode!=0 and "tests\\ours.rs" in out; print("red  " if red else "GREEN",name,"|",test,flush=True); print("\n".join(l for l in (r.stdout+r.stderr).splitlines() if "left:" in l or "right:" in l or "panicked" in l or " in " in l and "their" in l)[:900],flush=True)
            red or bad.append(name)
    for f,x in was.items(): (R/f).write_bytes(x)
print(len(bad),"stayed green",bad); sys.exit(bool(bad))
