"""What a look has for a rich text box in Windows Forms. For finding out, not for main."""
import os, pathlib, sys, time
os.environ["PROOF_WINDOW"] = "ways"; sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent / "rivals")]
from run import App
from routes import TOOLS
app, tool = App("winforms", witnessed=True), TOOLS["thirdhand-new"]()
try: time.sleep(1); print(tool.look(app)); print(tool.once(app, ("type", "Letter", "Dear all"))); time.sleep(.5); print(app.rows()[-3:])
finally: tool.close(); app.close()
