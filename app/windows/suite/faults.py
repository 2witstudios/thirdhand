"""Plants one fault after another in boxes.rs. Each has to turn its test red."""
import pathlib, subprocess, sys
at = pathlib.Path("crates/windows/src/boxes.rs"); whole = at.read_text("utf-8"); wrong = 0
FAULTS = {
    "any class of part is a text": ('            _ => return None,\n        };', '            _ => Role::Text,\n        };'),
    "other parts are passed over": ('            _ => return None,\n        };', '            _ => continue,\n        };'),
    "hidden parts count": ("_ if !shown(part) => return None,", "_ if false => return None,"),
    "any text will do": ("drawn == SS_LEFT.0", "drawn != SS_ICON.0"),
    "any picture will do": ("drawn == SS_ICON.0 && desk::title(part).is_empty()", "desk::title(part).is_empty()"),
    "a picture may have words": (" && desk::title(part).is_empty()", ""),
    "any number will do": (" && ANSWERS.contains(&id_in_parent(part))", ""),
    "any push button will do": ("own <= BS_DEFPUSHBUTTON as u16", "own & 15 <= BS_DEFPUSHBUTTON as u16"),
    "many texts": ("texts.len() == 1", "!texts.is_empty()"),
    "an empty text": (" && !texts[0].control.value.is_empty()", ""),
    "no button": (" && all.len() > 2", ""),
    "many pictures": (" && pictures < 2", ""),
    "a long text": (" && !all.iter().any(long)", ""),
    "the box's own state": ("[window, within]", "[window]"),
    "the number of parts": ("before == now.len() && ", ""),
    "the words": (" && o.control.words() == n.control.words()", ""),
}
for name, (a, b) in {"nothing": ("", ""), **FAULTS}.items():
    if name != "nothing" and whole.count(a) != 1: print("NOT PLANTED", name, whole.count(a)); wrong += 1; continue
    at.write_text(whole.replace(a, b) if a else whole, "utf-8", newline="\n")
    r = subprocess.run("cargo test -q --locked -p windows-hands --lib boxes".split(), capture_output=True, text=True, encoding="utf-8"); red = r.returncode != 0
    why = [l for l in (r.stdout + r.stderr).splitlines() if "panicked" in l or l.startswith("[\"") or "error" in l][:3]
    print(f"{name}: {'red' if red else 'green'} {why}", flush=True); wrong += red == (name == "nothing") or "error[" in r.stderr
at.write_text(whole, "utf-8"); sys.exit(wrong)
