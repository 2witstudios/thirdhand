# put.py <version> <file> <message>: a commit with only this workflow on PurePoint's branch pu/sign-thirdhand-<version>, by the API: nothing is cloned here.
import json,re,subprocess,sys
version,file,message=sys.argv[1:]
P="repos/2witstudios/PurePoint"; B="pu/sign-thirdhand-"+version; TAG=f"sign-thirdhand-{version}-1"
text=open(file).read()
if re.search(r"\[(skip ci|ci skip|no ci|skip actions|actions skip)\]|^skip-checks:",message,re.I|re.M): sys.exit("this message would keep the tag from starting anything")
if f'  push: {{ tags: ["{TAG}"] }}\n' not in text or set(re.findall(r"sign-thirdhand-\d[\w.-]*",text))!={TAG}: sys.exit(f"the file isn't started by {TAG} alone")
def api(path,body=None,method=None,absent=False):
    a=["gh","api",f"{P}/{path}"]+(["-X",method] if method else [])+(["--input","-"] if body else [])
    r=subprocess.run(a,input=json.dumps(body) if body else None,text=True,capture_output=True)
    if r.returncode==0: return json.loads(r.stdout)
    if absent and "(HTTP 404)" in r.stderr: return None
    sys.exit(f"{path}: {r.stderr.strip()}")
at=api(f"git/ref/heads/{B}",absent=True); parent=(at or api("git/ref/heads/main"))["object"]["sha"]
tree=api(f"git/commits/{parent}")["tree"]["sha"]
t=api("git/trees",{"base_tree":tree,"tree":[{"path":".github/workflows/sign-thirdhand.yml","mode":"100644","type":"blob","content":text}]})["sha"]
me={"name":"2witstudios","email":"215594107+2witstudios@users.noreply.github.com"}
c=api("git/commits",{"message":message+"\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>","tree":t,"parents":[parent],"author":me,"committer":me})["sha"]
r=api(f"git/refs/heads/{B}",{"sha":c},"PATCH") if at else api("git/refs",{"ref":f"refs/heads/{B}","sha":c})
if r["object"]["sha"]!=c: sys.exit(f"{B} isn't at {c}")
print(c)
