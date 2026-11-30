#!/usr/bin/env python3
"""luau-lsp'ye LSP üzerinden tamamlama ve tanılama sorar (VS Code yerine).
Kullanım: complete.py <luau-lsp yolu>"""
import json, pathlib, subprocess, sys

here = pathlib.Path(__file__).resolve().parent
lsp = subprocess.Popen([sys.argv[1], "lsp", f"--definitions={here / 'rowl.d.luau'}"],
                       stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

def send(msg):
    body = json.dumps({"jsonrpc": "2.0", **msg}).encode()
    lsp.stdin.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
    lsp.stdin.flush()

def recv():
    length = 0
    while (line := lsp.stdout.readline().strip()):
        if line.lower().startswith(b"content-length"):
            length = int(line.split(b":")[1])
    return json.loads(lsp.stdout.read(length))

def wait(id_):
    while True:
        m = recv()
        if "method" in m and "id" in m:  # sunucunun isteği
            items = m.get("params", {}).get("items", [])
            send({"id": m["id"], "result": [{} for _ in items] if m["method"] == "workspace/configuration" else None})
        elif m.get("id") == id_:
            return m.get("result")

send({"id": 1, "method": "initialize",
      "params": {"processId": None, "rootUri": here.as_uri(), "capabilities": {}}})
wait(1)
send({"method": "initialized", "params": {}})
src = "export type State = { gold: number, visits: number }\nlocal function f(state: State)\n    state.\n    local _x = 1\n    rowl.\nend\n"
uri = (here / "tamamlama.luau").as_uri()
send({"method": "textDocument/didOpen",
      "params": {"textDocument": {"uri": uri, "languageId": "luau", "version": 1, "text": src}}})
for i, (line, label) in enumerate([(2, "state."), (4, "rowl.")], start=2):
    send({"id": i, "method": "textDocument/completion",
          "params": {"textDocument": {"uri": uri}, "position": {"line": line, "character": 4 + len(label)}}})
    r = wait(i) or []
    items = r["items"] if isinstance(r, dict) else r
    print(label, "->", ", ".join(f"{x['label']}: {x.get('detail', '?')}" for x in items))
lsp.kill()
