#!/usr/bin/env python3
"""Mock lokal GitHub Releases untuk menguji cek pembaruan Morph.
Jalankan: python3 mock_update.py [port]  lalu
MORPH_UPDATE_URL=http://127.0.0.1:PORT/repos/x/y/releases/latest MORPH_CHECK_UPDATE_CLI=1 ./morph
"""
import hashlib, json, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

PAYLOAD = b"MZ" + b"Morph-Setup-mock-installer-" * 4000  # installer bohongan untuk uji
DIGEST = "sha256:" + hashlib.sha256(PAYLOAD).hexdigest()
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 18901

class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        if self.path.endswith("/releases/latest"):
            body = json.dumps({
                "tag_name": "v9.9.9",
                "name": "Morph v9.9.9 (mock uji)",
                "body": "## Yang baru\n- Maskot lebih lincah\n- Perbaikan pengingat minum\n(Mock lokal untuk pengujian, bukan rilis asli.)",
                "assets": [{
                    "name": "Morph-Setup.exe",
                    "browser_download_url": f"http://127.0.0.1:{PORT}/download/Morph-Setup.exe",
                    "size": len(PAYLOAD),
                    "digest": DIGEST,
                }],
            }).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif self.path.startswith("/download/"):
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(len(PAYLOAD)))
            self.end_headers()
            self.wfile.write(PAYLOAD)
        else:
            self.send_response(404); self.end_headers()

print(f"mock GitHub Releases di http://127.0.0.1:{PORT} payload={len(PAYLOAD)}B digest={DIGEST}")
HTTPServer(("127.0.0.1", PORT), H).serve_forever()
