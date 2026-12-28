"""Leaves the fault of not asking again right before, with 5 ms going by, in the sources."""
import re
src=open("plants.py",encoding="utf8").read(); head=src[:src.index("check=")]; exec(head)
name,edits,_=[p for p in P if p[0].startswith("not asked again right before")][0]
for f,a,b in edits:
    t=(R/f).read_bytes().decode().replace("\r\n","\n"); assert t.count(a)==1; (R/f).write_bytes(t.replace(a,b).encode())
print("planted:",name)
