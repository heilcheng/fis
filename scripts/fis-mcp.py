#!/usr/bin/env python3
"""fis as an MCP server, for Claude Code, Codex, Antigravity and local agent harnesses.

fis ships this file inside the app (Contents/Resources/fis-mcp.py). Turn on
Settings, Agents, "Let AI agents use fis", then copy the setup from there. It runs as

    FIS_AGENT_TOKEN=<token from Settings> python3 fis-mcp.py

and speaks MCP (JSON-RPC 2.0 over stdin and stdout) to the agent, and fis's own
line protocol to fis on 127.0.0.1:47836. It needs nothing but Python 3. The agent
only ever reaches the tabs of fis's Agent profile.
"""
import json
import os
import socket
import sys

PORT = int(os.environ.get("FIS_AGENT_PORT", "47836"))
TOKEN = os.environ.get("FIS_AGENT_TOKEN", "")
VERSION = "2025-06-18"

TAB = {"type": "integer", "description": "The agent tab to act on, from fis_tabs or fis_open. Leave out for the newest one."}
TOOLS = [
    ("fis_tabs", "List the tabs of fis's Agent profile, with their addresses and titles.", {}, []),
    ("fis_open", "Open an address in a new tab of fis's Agent profile and bring it to the front.", {"url": {"type": "string", "description": "An http or https address."}}, ["url"]),
    ("fis_goto", "Go to an address in an agent tab.", {"tab": TAB, "url": {"type": "string"}}, ["url"]),
    ("fis_read", "Read the page in an agent tab once it has loaded: its address, title, visible text, and every link, button and field numbered for fis_click and fis_type.", {"tab": TAB}, []),
    ("fis_click", "Click item n from the last fis_read of that tab.", {"tab": TAB, "n": {"type": "integer"}}, ["n"]),
    ("fis_type", "Type text into field n from the last fis_read, replacing what is there. Set submit to send the form.", {"tab": TAB, "n": {"type": "integer"}, "text": {"type": "string"}, "submit": {"type": "boolean"}}, ["n", "text"]),
    ("fis_scroll", "Scroll the page by a number of points, down if positive.", {"tab": TAB, "by": {"type": "number"}}, []),
    ("fis_back", "Go back in an agent tab.", {"tab": TAB}, []),
    ("fis_snapshot", "A picture of the page in an agent tab, as a JPEG.", {"tab": TAB}, []),
    ("fis_eval", "Run JavaScript in an agent tab and return the result, only on local development servers such as http://localhost:3000.", {"tab": TAB, "code": {"type": "string"}}, ["code"]),
    ("fis_close", "Close an agent tab.", {"tab": TAB}, []),
    ("fis_wait_task", "Wait up to 50 seconds for a task the user gives from fis (File, Ask an Agent). Returns {task, text}, or task null when none came.", {}, []),
    ("fis_report", "Report back on a task from fis_wait_task: what you did and what you found. fis shows it to the user.", {"task": {"type": "integer"}, "text": {"type": "string"}}, ["task", "text"]),
]


class Fis:
    def __init__(self):
        self.sock = None
        self.file = None
        self.next = 0

    def connect(self):
        if not TOKEN:
            raise RuntimeError("FIS_AGENT_TOKEN is not set: copy the setup from fis Settings, Agents")
        try:
            self.sock = socket.create_connection(("127.0.0.1", PORT), timeout=60)
        except OSError:
            raise RuntimeError("fis is not listening: open fis and turn on Settings, Agents, Let AI agents use fis")
        self.file = self.sock.makefile("rwb")
        self.file.write(f"FIS-AGENT {TOKEN}\n".encode())
        self.file.flush()
        hello = self.file.readline()
        if not hello:
            self.close()
            raise RuntimeError("fis refused the token: copy the setup again from fis Settings, Agents")

    def close(self):
        try:
            if self.sock:
                self.sock.close()
        finally:
            self.sock = None
            self.file = None

    def call(self, method, params):
        for attempt in range(2):
            try:
                if not self.file:
                    self.connect()
                self.next += 1
                self.file.write((json.dumps({"id": self.next, "method": method, "params": params}) + "\n").encode())
                self.file.flush()
                line = self.file.readline()
                if not line:
                    raise ConnectionError("fis closed the connection")
                return json.loads(line)
            except (OSError, ConnectionError):
                self.close()
                if attempt:
                    raise RuntimeError("lost the connection to fis")
        return {"error": "unreachable"}


fis = Fis()


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def tool_result(name, args):
    method = name.removeprefix("fis_")
    if method == "wait_task":
        args = {**args, "agent": os.environ.get("FIS_AGENT_NAME", "An agent")}
    try:
        answer = fis.call(method, args)
    except RuntimeError as e:
        return {"content": [{"type": "text", "text": str(e)}], "isError": True}
    if "error" in answer:
        return {"content": [{"type": "text", "text": answer["error"]}], "isError": True}
    answer.pop("id", None)
    if method == "snapshot" and "jpeg" in answer:
        return {"content": [{"type": "image", "data": answer["jpeg"], "mimeType": "image/jpeg"}]}
    return {"content": [{"type": "text", "text": json.dumps(answer, ensure_ascii=False, indent=1)}]}


def handle(request):
    method = request.get("method")
    rid = request.get("id")
    if method == "initialize":
        asked = request.get("params", {}).get("protocolVersion", VERSION)
        return {"protocolVersion": asked, "capabilities": {"tools": {}}, "serverInfo": {"name": "fis", "version": "0.1.0"},
                "instructions": "fis is a private Mac browser. These tools drive the tabs of its Agent profile only, in front of the user. Read a page before clicking or typing; items are numbered by fis_read."}
    if method == "tools/list":
        return {"tools": [{"name": n, "description": d, "inputSchema": {"type": "object", "properties": p, "required": r}} for n, d, p, r in TOOLS]}
    if method == "tools/call":
        params = request.get("params", {})
        return tool_result(params.get("name", ""), params.get("arguments") or {})
    if method == "ping":
        return {}
    if rid is not None:
        raise LookupError(method)
    return None


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            request = json.loads(line)
        except json.JSONDecodeError:
            continue
        rid = request.get("id")
        try:
            result = handle(request)
        except LookupError:
            send({"jsonrpc": "2.0", "id": rid, "error": {"code": -32601, "message": "method not found"}})
            continue
        if rid is not None and result is not None:
            send({"jsonrpc": "2.0", "id": rid, "result": result})


if __name__ == "__main__":
    main()
