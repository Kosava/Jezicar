"""Lokalni prijemnik iza HTTPS posrednika sa ograničenjem broja zahteva i pristupa."""
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from tempfile import NamedTemporaryFile

QUEUE = Path.home() / ".local/share/jezicar/primljeno"


def valid(text):
    header, *lines = text.split("\n")
    if header != "Izvor\tZamena":
        return False
    if lines and not lines[-1]:
        lines.pop()
    for row in lines:
        fields = row.split("\t")
        if len(fields) != 2 or fields[0].casefold() == fields[1].casefold():
            return False
        for word in fields:
            if not word or len(word) > 90 or not word[0].isalpha():
                return False
            if any(not c.isalpha() and c not in " -’'" for c in word):
                return False
    return bool(lines)


class Receiver(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/predlozi":
            return self.send_error(404)
        if self.headers.get_content_type() != "text/tab-separated-values":
            return self.send_error(415)
        self.connection.settimeout(10)
        try:
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size <= 524288 or self.headers.get("Transfer-Encoding"):
                return self.send_error(413)
            body = self.rfile.read(size)
            if len(body) != size or not valid(body.decode("utf-8")):
                return self.send_error(400)
        except ValueError:
            return self.send_error(400)
        QUEUE.mkdir(mode=0o700, parents=True, exist_ok=True)
        with NamedTemporaryFile(dir=QUEUE, delete=False) as f:
            f.write(body)
        Path(f.name).rename(f.name + ".tsv")
        self.send_response(201)
        self.end_headers()


if __name__ == "__main__":
    with HTTPServer(("127.0.0.1", 8765), Receiver) as server:
        server.serve_forever()
