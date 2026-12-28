import http.server, sys
page, log, port = sys.argv[1], sys.argv[2], int(sys.argv[3])
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        ok = self.path in ("/ours", "/theirs"); self.send_response(200 if ok else 404); self.send_header("Content-Type", "text/html; charset=utf-8"); self.end_headers()
        if ok: self.wfile.write(open(page, "rb").read())
    def do_POST(self):
        row = self.rfile.read(int(self.headers["Content-Length"])).decode(); open(log, "a").write(row + "\n"); self.send_response(204); self.end_headers()
http.server.ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
