import sys
def r(p,a,b):
    p="crates/windows/src/"+p; t=open(p,encoding="utf8").read(); assert t.count(a)==1,(p,a,t.count(a)); open(p,"w",encoding="utf8",newline="\n").write(t.replace(a,b))
if sys.argv[1]=="unasked":
    r("act.rs","        person::can_work(false)?;\n        let answer = classic","        let answer = classic"); r("act.rs","menus, pages,\n    panels, person, quirks,","menus, pages,\n    panels, quirks,"); r("classic.rs","        person::can_work(false)?;\n",""); r("classic.rs","desk, focus, person}","desk, focus}")
