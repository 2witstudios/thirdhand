import sys
def r(p,a,b):
    t=open(p,encoding="utf8").read(); assert t.count(a)==1,(p,a); open(p,"w",encoding="utf8",newline="\n").write(t.replace(a,b))
S="crates/windows/src/session.rs"
if sys.argv[1]=="no-name":
    r(S,"n.control.label == control.label","n.control.role == control.role"); r(S,"is.role != control.role || is.label != control.label ||","is.role != control.role ||")
