"""Not to merge. Has one checkout say how long each part of a click in front takes, and adds a row that does such clicks."""
import sys
root = sys.argv[1]


def edit(path, *changes):
    text = open(f"{root}/{path}").read()
    for old, new in changes:
        assert text.count(old) == 1, (path, old, text.count(old))
        text = text.replace(old, new)
    open(f"{root}/{path}", "w").write(text)


edit("crates/engine/src/watch.rs",
     ("        let came = lease.watch.spend(forward, before, end, LATE);\n",
      "        let came = lease.watch.spend(forward, before, end, LATE);\n"
      "        eprintln!(\"ASKS came {} {}\", lease.watch.now().since(began).as_micros(), came.is_ok());\n"),
     ("            let mut now = self.watch.read_until(Scope::Visible, end).map_err(Undone::Over)?;\n",
      "            let at = self.watch.now();\n"
      "            let read = self.watch.read_until(Scope::Visible, end);\n"
      "            eprintln!(\"ASKS read {} {}\", self.watch.now().since(at).as_micros(), read.is_ok());\n"
      "            let mut now = read.map_err(Undone::Over)?;\n"),
     ("            match self.watch.spend(permit, &seen, end, NO_TIME) {\n",
      "            let at = self.watch.now();\n"
      "            let spent = self.watch.spend(permit, &seen, end, NO_TIME);\n"
      "            eprintln!(\"ASKS spent {} {}\", self.watch.now().since(at).as_micros(), spent.is_ok());\n"
      "            match spent {\n"),
     ("        self.watch.hands.give_back();\n        // A second panic",
      "        eprintln!(\"ASKS lease {}\", self.watch.now().since(self.began).as_micros());\n"
      "        self.watch.hands.give_back();\n        // A second panic"))

if "page && s.is_browsers_list(&el, until)?" in open(f"{root}/crates/mac/src/act.rs").read():
    edit("crates/mac/src/act.rs",
         ("page && s.is_browsers_list(&el, until)?",
          "page && {\n        let at = clock::now();\n        let is = s.is_browsers_list(&el, until);\n"
          "        eprintln!(\"ASKS question {} {}\", clock::now().since(at).as_micros(), is.is_ok());\n        is?\n    }"))

edit("crates/mac/tests/mac/undrawn.rs",
     ("    // A red one keeps none of the others from being gone through.",
      "    if std::env::var(\"THIRDHAND_ASKS\").is_ok() {\n        return t.asks();\n    }\n"
      "    // A red one keeps none of the others from being gone through."),
     ("    /// One that stays in sight is waited for once, and never again.\n",
      '''    /// Clicks that need the front. Each second one right after the window came out of the Dock, the first too: from then on another app has
    /// the front.
    fn asks(&self) {
        for n in 0..10 {
            let (out, from) = (n % 2 == 0, mark());
            if out {
                raw::minimises(self.pid, true);
                let _ = said(from, "changed ", 3000);
                pause(1000);
            }
            // With no other window about, macOS leaves the browser in front, and then nothing is lent.
            let run = u32::try_from(self.pid).unwrap();
            if form::front() == Some(run) {
                assert!(Command::new("open").arg(&self.folder).status().unwrap().success());
                form::wait("Finder in front", || form::front().filter(|f| *f != run));
                pause(1000);
            }
            let (want, from) = (format!("Buy {}", self.now()), mark());
            let other = form::front().is_some_and(|f| f != run);
            eprintln!("ASKS round {out} {other}");
            let step = self.act(&json!([{"do": "front"}, {"do": "click", "target": want}]));
            let pressed = said(from, "pressed ", 1000).is_some();
            let late = step.text.contains("enough time in front");
            eprintln!("ASKS end {} {pressed} {late} {}", step.failed, step.text.replace('\\n', " / ").chars().take(260).collect::<String>());
            pause(300);
        }
    }

    /// One that stays in sight is waited for once, and never again.
'''))
