"""since.py <callers.rs>: whether the first PurePoint for Windows that is trusted is named. Without it nobody could answer in its chat."""
import pathlib, re, sys

named = re.findall(r"^const SINCE: Option<Version> = (.*);$", pathlib.Path(sys.argv[1]).read_text(encoding="utf8"), re.M)
if len(named) != 1 or not re.fullmatch(r"Some\(\[0, \d+, \d+\]\)", named[0]): sys.exit(f"SINCE has to name a published PurePoint for Windows: {named}")
print("trusted for Windows: PurePoint from", named[0])
