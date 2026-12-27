"""The pages whose addresses we ask browsers about, on two sites of this machine: A is localhost, B is 127.0.0.1."""
import http.server, socketserver, threading, time

def page(title, body): return f'<!doctype html><meta charset=utf-8><html lang=en><title>{title}</title><h1>{title}</h1>{body}'
PARAGRAPH = "<p>" + "The ship lay at anchor while the crew carried the parcels up from the quay, counted them twice, and wrote each one down in the book. " * 6 + "</p>"

def pages(a, b):
    """Each path with its page."""
    return {
        "/plain": page("Plain page", '<label>Card <input value="typed here"></label>'),
        "/blob": page("Before the blob", "<script>location = URL.createObjectURL(new Blob(['<title>Blob page</title><h1>Blob page</h1>'], {type: 'text/html'}))</script>"),
        "/data": page("Before the data", """<a id=go href="data:text/html,<title>Data page</title><h1>Data page</h1>">go</a><iframe title="Data frame" src="data:text/html,<h1>Data frame</h1>"></iframe>"""),
        # A file of the page's own, which only Chromium's browsers have had. As the page, and in a frame.
        "/filesystem": page("Before the file", """<p id=said>Nothing yet</p><script>
            const say = t => { said.textContent = t }, ask = window.webkitRequestFileSystem
            ask ? ask(0, 1e6, fs => fs.root.getFile('f.html', {create: true}, f => f.createWriter(w => { w.onwriteend = () => {
              const url = f.toURL(), i = document.createElement('iframe'); i.title = 'File frame'; i.src = url; document.body.append(i); say('It has ' + url); setTimeout(() => { location = url }, 1500) }
              w.write(new Blob(['<title>File page</title><h1>File page</h1>'], {type: 'text/html'})) })), e => say('Refused: ' + e)) : say('This browser has no such files')</script>"""),
        "/article": page("An article", "<article>" + PARAGRAPH * 8 + "</article>"),
        # Five frames: empty from the start; written by this page; one whose own site sends it to about:blank and then, from another
        # frame of that site, writes in it; one from another site; and one written out in the page.
        "/frames": page("Frames of a page", f"""<iframe title="Empty"></iframe><iframe title="Written by A" id=w></iframe>
            <iframe title="Sent by B" name=sent src="{b}/leaves"></iframe><iframe title="Of B" src="{b}/writes"></iframe>
            <iframe title="Srcdoc" srcdoc="<h1>Srcdoc frame</h1><input aria-label='In srcdoc'>"></iframe>
            <script>w.contentDocument.body.innerHTML = '<h1>Written by A</h1><input aria-label="In the frame of A">'</script>"""),
        "/leaves": page("Leaves", "<script>setTimeout(() => { location = 'about:blank' }, 500)</script>"),
        "/writes": page("Of B", """<p id=said>Nothing yet</p><script>const write = setInterval(() => { try {
            const d = parent.frames.sent.document; if (d.URL !== 'about:blank') return; d.body.innerHTML = '<h1>Written by B</h1><input aria-label="In the frame B sent">'
            said.textContent = 'B wrote in it; origin there: ' + parent.frames.sent.origin; clearInterval(write) } catch (e) { said.textContent = 'Refused: ' + e } }, 200)</script>"""),
        "/prompt": page("Asks", "<script>setTimeout(() => prompt('What is the code on the back?', 'preset'), 800)</script>"),
        "/redirect": page("Before the redirect", f"<script>setTimeout(() => {{ location = '{a}/slow' }}, 1500)</script>"),
        "/late": page("After the redirect", "<p>Arrived</p>"),
    }

class Server(http.server.ThreadingHTTPServer):
    # Python's own looks this computer's name up as it starts, and macOS then asks the person about local networks.
    def server_bind(self): socketserver.TCPServer.server_bind(self); self.server_name, self.server_port = self.server_address[:2]

def serve():
    """Serves them, and answers with the two sites."""
    class Page(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def do_GET(self):
            port = self.server.server_port; a, b = f"http://localhost:{port}", f"http://127.0.0.1:{port}"
            # A answers slowly that the page has moved to B, and B answers slowly too.
            if self.path == "/slow": time.sleep(1.5); self.send_response(302); self.send_header("Location", f"{b}/late"); self.send_header("Content-Length", "0"); self.end_headers(); return
            if self.path == "/late": time.sleep(1.5)
            body = pages(a, b).get(self.path, "").encode()
            self.send_response(200 if body else 404); self.send_header("Content-Type", "text/html; charset=utf-8"); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    server = Server(("127.0.0.1", 0), Page); threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://localhost:{server.server_port}", f"http://127.0.0.1:{server.server_port}"
