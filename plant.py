import sys
def r(p,a,b):
    p="crates/windows/src/"+p; t=open(p,encoding="utf8").read(); assert t.count(a)==1,(p,a,t.count(a)); open(p,"w",encoding="utf8",newline="\n").write(t.replace(a,b))
T="typed.rs"
{"mend":lambda:None,
 "no-key":lambda:r(T,"        self.last = Some(at);\n        self.went()","        let _ = at;\n        self.went()"),
 "no-end":lambda:r(T,"    lock(&TYPED).over(ears::tick());","    let _ = ears::tick();"),
 "no-time":lambda:r("ears.rs","typed::pressed(at);","typed::pressed(tick());"),
 "forgets":lambda:r("ears.rs","    let Some(process) = Process::open(pid).filter(|p| !p.over()) else { return false };\n    if lines","    lines.remove(&pid);\n    let Some(process) = Process::open(pid).filter(|p| !p.over()) else { return false };\n    if lines"),
 "no-itself":lambda:r("front.rs","    } else if matches!(front.by, Who::Us(_)) {","    } else if matches!(front.by, Who::Us(_)) && false {"),
 "no-wait":lambda:r(T,"    lock(&TYPED).open(pid) &&","    false && lock(&TYPED).open(pid) &&"),
 "ours":lambda:r("ears.rs","if key.ExtraInformation as usize != OURS {","if key.ExtraInformation as usize != OURS || true {"),
 "no-wait-click":lambda:r("beside.rs","    if called() || ears::unheard(last) && missed() {","    if called() || ears::unheard(last) && missed() && false {")}[sys.argv[1]]()
