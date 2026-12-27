"""Breaks the guard on purpose, one by one: each has to fail a test. try.py PART PARTS"""
import subprocess,sys,os,time
E='crates/engine/src/'; A='crates/asking/src/'; H='crates/server/src/host.rs'
B=[
('using.rs',"Source::Address => false,","Source::Address => self == Kind::Agrees,"),
('using.rs',"Source::Address => false,","Source::Address => self == Kind::Does,"),
('using.rs',"Source::Address => false,","Source::Address => self == Kind::Known,"),
('using.rs',"Source::Warnings => self != Kind::Does,","Source::Warnings => true,"),
('using.rs',"Source::Agreed | Source::Filled => self != Kind::Agrees,","Source::Agreed => self != Kind::Agrees,\n            Source::Filled => true,"),
('using.rs',"Source::Agreed | Source::Filled => self != Kind::Agrees,","Source::Agreed => true,\n            Source::Filled => self != Kind::Agrees,"),
('using.rs',"Source::Refused => self != Kind::Refuses,","Source::Refused => true,"),
('using.rs',"Source::Saved => self != Kind::Saves,","Source::Saved => true,"),
('using.rs',"Source::Unknown => self != Kind::Does,","Source::Unknown => true,"),
('using.rs',"Source::Unread => matches!(self, Kind::Known | Kind::Looks),","Source::Unread => true,"),
('using.rs',"let agrees = answer == Some(Answers::Agrees) || names::agrees(&c.label);","let agrees = answer == Some(Answers::Agrees);"),
('says.rs',"question(t) || !risks(t).is_empty() || !amounts(t).is_empty()","question(t)"),
('using.rs',"if set.tick == Some(Tick::Off) {","if set.tick.is_some() {"),
('using.rs',"            && !self.texts.iter().any(against)\n",""),
('using.rs',"unknown).collect()","None::<Risk>).collect()"),
('asking.rs',"        all += &format!(\", which opens and uses {site}\");",""),
('deeds.rs',"|| !sums.is_empty() && PAYS.has(&words)",""),
('deeds.rs',"&& one(clear.trim_end().trim_end_matches(['?', '？']))",""),
('deeds.rs',"(answers(name).is_some() || agrees(name))","(answers(name) == Some(crate::names::Answers::Agrees) || agrees(name))"),
('names.rs',"risks.extend(hidden.into_iter().chain([Risk::Unread]));","risks = vec![Risk::Unread];"),
('view.rs',"!others || !within(c)","!within(c)"),
('place.rs',"Some(p.trim_start_matches('0'))","Some(p)"),
('place.rs',"(!number || host.parse::<std::net::Ipv4Addr>().is_ok())","true"),
('own.rs',"ADDRESSES.has(&spaced(&readable(field)))","ADDRESSES.has(&spaced(&readable(field))) || known(field)"),
('using.rs',"Source::Picture => !matches!(self, Kind::Agrees | Kind::Does),","Source::Picture => self != Kind::Agrees,"),
('using.rs',"Source::Picture => !matches!(self, Kind::Agrees | Kind::Does),","Source::Picture => self != Kind::Does,"),
('using.rs',"step.topic &= !step.unsure && sold;","step.topic &= sold;"),
('using.rs',"            && !self.unsure\n",""),
('using.rs',"        self.view.cut || nameless","        nameless"),
('using.rs',"leads && !blank(&c.label) && ","leads && "),
('says.rs',"Some(Tick::On | Tick::Mixed)","Some(Tick::On)"),
('draft.rs',"matches!(c.tick, Some(Tick::On | Tick::Mixed))","false"),
('draft.rs',"Role::Text | Role::Heading => !picture","Role::Text | Role::Heading => false"),
('asking.rs',"whole &= !unread &&","whole &="),
('again.rs',"    if AGAIN.has(&all) {","    if false {"),
('again.rs'," || word == \"return\"",""),
('again.rs',"BEFORE.iter().find_map(rest).unwrap_or(word)","word"),
('names.rs'," || list.has(&again)",""),
('found.rs',"            risks.push(Risk::Unclear);\n",""),
('table.rs',"None | Some(Answer::Allow) if !nevers","Some(Answer::Allow) if !nevers"),
('table.rs',"let hides = deed.unread && ","let hides = "),
('table.rs',"            if !names.is_empty() {\n","            if false {\n"),
('table.rs',"What::See | What::Front | What::Unclear","What::See | What::Front | What::Unclear | What::Change"),
('using.rs',"            return Some(Risk::Unread);","            return Some(Risk::Unclear);"),
('using.rs',"any || !legible(self.c) || ","any || "),
('using.rs',"to.contains(&Site::Untold).then_some(Risk::Unread)","None"),
('using.rs',"let risk = if close { Risk::Unread }","let risk = if close { Risk::Unclear }"),
('using.rs',"    found.extend((!found.is_empty() && !told(&of.label)).then_some(Risk::Unread));\n",""),
('using.rs',"    found.extend((!all.iter().all(read)).then_some(Risk::Unread));\n",""),
('choosing.rs',"Found::new(Risk::Unread, name)","Found::new(Risk::Unclear, name)"),
('choosing.rs',"Found::new(Risk::Unread, \"an option","Found::new(Risk::Unclear, \"an option"),
('choosing.rs',"(!found.is_empty() && (close::unread(view, around, c, false) || !told(&c.label)))","false"),
('choosing.rs',"(!found.is_empty() && !legible(c))","false"),
('choosing.rs',"(!legible(c)).then_some","false.then_some"),
('choosing.rs',"(!found.is_empty() && !read)","false"),
('risk.rs',"        Thing::Hidden(why) => Some(Found::new(Risk::Unread,","        Thing::Hidden(why) => Some(Found::new(Risk::Unclear,"),
('risk.rs',"if *at == Cursor::Unseen { Risk::Unread }","if *at == Cursor::Unseen { Risk::Unclear }"),
('risk.rs',"to.is_empty().then_some(Risk::Unread)","None"),
('risk.rs',"(!told(name)).then_some(Risk::Unread)","None"),
('risk.rs',"if !risks.is_empty() && !path.iter().all(|p| told(p)) {","if false {"),
('risk.rs',"if !told(&c.label) || c.in_page() && view.cut {","if false {"),
('using.rs',"let any = answers && ","let any = false && "),
('using.rs',"(self.view.cut || nameless(self.around, self.c.id, true, false))","self.view.cut"),
('using.rs',"        self.partly().then_some(Risk::Unclear)","        None"),
('using.rs',"self.kind == Kind::Agrees || close::unread","close::unread"),
('using.rs',"!self.unsure","true") if False else ('using.rs'," && sold;",";"),
('using.rs',"|| c.stays() ||","|| c.leads.is_some() ||"),
('using.rs'," || sum(&c.value)",""),
('view.rs',"*to != Site::Untold && ",""),
('close.rs',"const CLOSE: usize = 5;","const CLOSE: usize = 6;"),
('close.rs',"const CLOSE: usize = 5;","const CLOSE: usize = 4;"),
('close.rs',"return view.cut || hidden(dialog);","return hidden(dialog);"),
('close.rs',"return view.cut || hidden(dialog);","return view.cut;"),
('close.rs',"        || hidden(own)\n",""),
('close.rs'," || last(own)",""),
('close.rs',"Role::Row | Role::Group","Role::Row"),
('close.rs',"else { return view.cut || hidden(around) }","else { return false }"),
('close.rs',"view.cut && !picture","view.cut"),
('deeds.rs',"\"the, how,","\"the, come, how,"),
('deeds.rs',"\"the, how,","\"the, comment, how,"),
('again.rs',"fits && known(rest)","fits && NAMES.knows(rest)"),
('again.rs',"words.strip_prefix(\" re \").map_or(words, |_| &words[3..])","words"),
]
B=[(E+f,x,y) for f,x,y in B]
drop=['unknown).collect()','let risk = if close','if *at == Cursor::Unseen','self.kind == Kind::Agrees || close::unread','view.cut && !picture','then_some(Risk::Unread)","None']
B=[b for b in B if not any(b[1].startswith(d) or d in b[1] for d in drop)]
fix={'(!found.is_empty() && (close::unread(view, around, c, false) || !told(&c.label)))':'(!found.is_empty() && (close::unread(view, around, c) || !told(&c.label)))'}
B=[(f,fix.get(x,x),'None::<Risk>' if y=='None' and f.endswith('risk.rs') else y) for f,x,y in B]
B+=[(E+f,x,y) for f,x,y in [
('using.rs','all, true).then_some(Risk::Unread)','all, true).then_some(Risk::Unclear)'),
('using.rs','let all = self.kind == Kind::Agrees && (self.dialog || self.small);','let all = false;'),
('using.rs','let does = if set.role.writes() { risks } else { names::risks };','let does = risks;'),
('habit.rs','c.secure || holds && name.is_some_and(named)','c.secure'),
('habit.rs','c.secure || holds && name.is_some_and(named)','holds && name.is_some_and(named)'),
('habit.rs','if c.role.writes() { called(c, view) } else { Some(&*c.label) }','Some(&*c.label)'),
('habit.rs','c.role.writes() || !blank(&c.value)','c.role.writes()'),
('habit.rs','names::password(name) || ',''),
('habit.rs',' || SECRETS_WITHIN.holds(&words)',''),
('habit.rs','SECRETS.has(&words) || ',''),
('habit.rs',"s.replace('”', \"””\")",'s'),
]]
G=B
B=[
(E+'jobs.rs',"all.retain(|yes| yes.lives(clocks));",""),
(E+'jobs.rs',"date.abs_diff(then + gone) <= DRIFT && ",""),
(E+'jobs.rs',"&& gone < AT_MOST && date < then + AT_MOST","&& gone < AT_MOST + 3600"),
(E+'jobs.rs',"filter(|_| stops == kept.stops)","filter(|_| true)"),
(E+'jobs.rs',"        kept.jobs.clear();\n",""),
(E+'jobs.rs',"given.filter(|_| caller.until_closed)","given"),
(E+'jobs.rs',".filter(|(date, _)| *date != NO_DATE)",""),
(E+'engine.rs',"if self.jobs.stops() != call.stops {","if false {"),
(E+'table.rs',"caller.job = caller.job.filter(|_| !caller.until_closed || jobs.clocks().is_some());",""),
(E+'table.rs',"b.from == From::Kept && b.id == rule.id","b.id == rule.id"),
(E+'table.rs',"filter(|by| by.from != From::Here)","filter(|_| true)"),
(E+'table.rs',"from: if its { from } else { From::Here }, id","from, id"),
(E+'run.rs',"            self.table.take_back(noted);\n",""),
(E+'front.rs',"self.table.note(self.at, &front, true);",""),
(E+'front.rs',".inspect_err(|_| self.table.take_back(came))",""),
(E+'front.rs',".inspect_err(|_| self.table.take_back(before))",""),
(E+'front.rs',"            self.table.note(self.at, permit.by(), true);\n            lease.act","            lease.act"),
(E+'opening.rs',".inspect_err(|_| table.take_back(noted))",""),
(H,"given.map_or_else(|| Err(\"`dev.purepoint/caller` is missing.\".into()), Caller::read)","given.map_or_else(|| Ok(caller.clone()), Caller::read)"),
(H,"Some(out.used).filter(|_| caller.speaks_for_person)","Some(out.used)"),
(A+'question.rs',"responses.as_ref().map_or(Answer::Unanswered(Why::Nobody), |r| said(r, &state.offers))","responses.as_ref().map_or(Answer::Yes(Word::Once), |r| said(r, &state.offers))"),
(A+'question.rs',"        self.always &= self.rule.is_some();\n",""),
(A+'question.rs',"if matches!(self.rule, Some(Rule::Place(_))) { \"\" } else { &self.message }","&self.message"),
(A+'answer.rs',"(Why::Withdrawn, \"withdrawn\"),","(Why::Timeout, \"withdrawn\"),"),
(A+'answer.rs',"map_or(Why::Nobody, |(why, _)| *why)","map_or(Why::Timeout, |(why, _)| *why)"),
(A+'answer.rs',"Some(\"decline\") if person","Some(\"decline\")"),
]
B=G+B
QUICK=[x for t in ['unread_ways','kept','table','unread','reach','named','attack_ninth','attack_eighth','every_way','every_name'] for x in ('--test',t)]
CALLS=[x for t in ['used','until_closed','attack_callers','attack_seventh','websites','set_right','rules','other','undone','prototype','questions'] for x in ('--test',t)]
part,parts=int(sys.argv[1]),int(sys.argv[2])
def run(args):
    # Its own group, so that a test which hangs goes with it.
    p=subprocess.Popen(['cargo','test','-q',*args],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,start_new_session=True)
    try: out,_=p.communicate(timeout=400)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid,9); p.communicate(); return ['hangs']
    if 'could not compile' in out: return ['COMPILE ERROR '+out[-600:]]
    bad=sorted({l[5:].split(' stdout')[0] for l in out.splitlines() if l.startswith('---- ')})
    return bad or ([] if p.returncode==0 else ['FAILED OTHERWISE '+out[-600:]])
if '--find' in sys.argv:
    for n,(f,a,b) in enumerate(B):
        c=open(f).read().count(a)
        if c!=1: print(n,f,'NOT FOUND',c,a[:60])
    print(len(B)); sys.exit()
left=0
base=run(['-p','engine','-p','server','-p','asking'])
if base: sys.exit('fails without a break: %s'%base[:4])
for n in range(part,len(B),parts):
    f,a,b=B[n]; o=open(f).read(); s=time.time()
    if o.count(a)!=1: print(n,f,'NOT FOUND',flush=True); left+=1; continue
    open(f,'w').write(o.replace(a,b))
    try:
        bad=run(['-p','engine',*QUICK]) if n<len(G) else run(['-p','engine','-p','server','-p','asking',*CALLS])
        late='' if bad else 'late '
        bad=bad or run(['--no-fail-fast','-p','engine','-p','server','-p','asking'])
    finally: open(f,'w').write(o)
    left+=not bad or bad[0].startswith(('COMPILE','FAILED'))
    print(n,f.split('/')[-1],a[:45].replace('\n',' ').strip(),'%ds'%(time.time()-s),'=>',late,bad[:3] or 'NOT NOTICED',flush=True)
sys.exit(left)
