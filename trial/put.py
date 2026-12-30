# put.py <version> <file> <message>: a commit with only this workflow on PurePoint's branch pu/sign-thirdhand-<version>, by the API: nothing is cloned here.
import base64,json,subprocess,sys
P="repos/2witstudios/PurePoint"; B="pu/sign-thirdhand-"+sys.argv[1]
def api(path,body=None,method=None):
    a=["gh","api",f"{P}/{path}"]+(["-X",method] if method else [])+(["--input","-"] if body else [])
    r=subprocess.run(a,input=json.dumps(body) if body else None,text=True,capture_output=True)
    return json.loads(r.stdout) if r.returncode==0 else None
at=api(f"git/ref/heads/{B}"); parent=(at or api("git/ref/heads/main"))["object"]["sha"]
tree=api(f"git/commits/{parent}")["tree"]["sha"]
t=api("git/trees",{"base_tree":tree,"tree":[{"path":".github/workflows/sign-thirdhand.yml","mode":"100644","type":"blob","content":open(sys.argv[2]).read()}]})["sha"]
me={"name":"2witstudios","email":"215594107+2witstudios@users.noreply.github.com"}
c=api("git/commits",{"message":sys.argv[3]+"\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>","tree":t,"parents":[parent],"author":me,"committer":me})["sha"]
r=api(f"git/refs/heads/{B}",{"sha":c},"PATCH") if at else api("git/refs",{"ref":f"refs/heads/{B}","sha":c})
print(c, bool(r))
