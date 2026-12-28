p="crates/windows/src/lib.rs"; t=open(p,encoding="utf8").read().replace("\r\n","\n")
a="                session.sure_of(window, false).map_err(No::reading)?;\n"; assert t.count(a)==1
open(p,"w",encoding="utf8",newline="\n").write(t.replace(a,"                let _ = window;\n"))
