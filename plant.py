p="crates/windows/src/pages.rs"; t=open(p,encoding="utf8").read(); a="node.control.role == Role::Row && draws(&node)"; assert t.count(a)==1
open(p,"w",encoding="utf8",newline="\n").write(t.replace(a,"false && draws(&node)"))
