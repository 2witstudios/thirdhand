import sys
def r(p,a,b):
    p="crates/windows/src/"+p; t=open(p,encoding="utf8").read(); assert t.count(a)==1,(p,a,t.count(a)); open(p,"w",encoding="utf8",newline="\n").write(t.replace(a,b))
{"mend":lambda:None,
 "traced":lambda:(r("boxes.rs","    let ((tell, told), before) = (channel(), how_many(app));","    let ((tell, told), before) = (channel(), how_many(app));\n    let began = clock::now();"),
   r("boxes.rs","            return said.ok();",'            clock::trace(&format!("waited {:?}: said {}, time over {}, boxes {} before {before}", clock::now().since(began), said.is_ok(), clock::left(until).is_zero(), how_many(app)));\n            return said.ok();')),
 "no-since":lambda:r("order.rs","    if ears::switched_since(since) || ","    let _ = since;\n    if "),
 "no-usable":lambda:r("beside.rs","last == window || !desk::usable(last) && ","")}[sys.argv[1]]()
