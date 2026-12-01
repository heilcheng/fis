#!/usr/bin/env python3
"""Hand the tasks you give in fis to an agent, and its reports back to fis.

In fis, File, Ask an Agent queues a task such as "compare the price of this kettle on
Amazon and John Lewis". This runner waits for tasks, runs your agent once per task
with the task as its last argument, and sends what the agent printed back to fis,
which shows it to you. The agent does the browsing itself, in fis's Agent tabs,
through the fis MCP tools, so set those up first (fis Settings, Agents).

    FIS_AGENT_TOKEN=<token> python3 fis-agent-runner.py -- claude -p --allowedTools mcp__fis
    FIS_AGENT_TOKEN=<token> python3 fis-agent-runner.py -- codex exec --full-auto
    FIS_AGENT_TOKEN=<token> FIS_AGENT_NAME="Grok Bot" python3 fis-agent-runner.py -- grok-bot --prompt

Any command works if it takes a prompt as its last argument and prints its answer:
a local model harness, a bot, or another coding agent. Needs nothing but Python 3.
"""
import json
import os
import socket
import subprocess
import sys
import time

PORT = int(os.environ.get("FIS_AGENT_PORT", "47836"))
TOKEN = os.environ.get("FIS_AGENT_TOKEN", "")
LIMIT = int(os.environ.get("FIS_TASK_MINUTES", "20")) * 60
# The name fis shows while the agent works, such as "Grok Bot: working on ...".
NAME = os.environ.get("FIS_AGENT_NAME", "")

BRIEF = """You are working for me in fis, my web browser, through its MCP tools (fis_open, fis_read, fis_click, fis_type, fis_scroll, fis_back, fis_snapshot). They drive the tabs of fis's Agent profile, which I can watch. Read a page before clicking or typing; items are numbered by fis_read. Do not buy anything, sign in, or send anything on my behalf. When you are done, answer with a short report: what you did, what you found, and the addresses you used.

My task: """


def connect():
    s = socket.create_connection(("127.0.0.1", PORT), timeout=70)
    f = s.makefile("rwb")
    f.write(f"FIS-AGENT {TOKEN}\n".encode())
    f.flush()
    if not f.readline():
        raise SystemExit("fis refused the token: copy the runner again from fis Settings, Agents")
    return s, f


def call(f, method, params, n):
    f.write((json.dumps({"id": n, "method": method, "params": params}) + "\n").encode())
    f.flush()
    line = f.readline()
    if not line:
        raise ConnectionError("fis closed the connection")
    return json.loads(line)


def main():
    if "--" not in sys.argv or sys.argv.index("--") == len(sys.argv) - 1:
        raise SystemExit(__doc__)
    if not TOKEN:
        raise SystemExit("FIS_AGENT_TOKEN is not set: copy the runner from fis Settings, Agents")
    agent = sys.argv[sys.argv.index("--") + 1:]
    name = NAME or os.path.basename(agent[0]).replace("-", " ").title()
    n = 0
    print(f"Waiting for tasks from fis. Each one runs: {' '.join(agent)} <task>", flush=True)
    while True:
        try:
            s, f = connect()
        except OSError:
            print("fis is not listening; trying again in 5 seconds (is Agent mode on?)", flush=True)
            time.sleep(5)
            continue
        try:
            while True:
                n += 1
                got = call(f, "wait_task", {"agent": name}, n)
                if not got.get("task"):
                    continue
                task, text = got["task"], got.get("text", "")
                print(f"\nTask {task}: {text}", flush=True)
                try:
                    done = subprocess.run(agent + [BRIEF + text], capture_output=True, text=True, timeout=LIMIT)
                    report = (done.stdout or "").strip() or (done.stderr or "").strip() or "The agent printed nothing."
                except subprocess.TimeoutExpired:
                    report = f"The agent ran out of time after {LIMIT // 60} minutes."
                except FileNotFoundError:
                    report = f"Could not start {agent[0]}: is it installed and on PATH?"
                print(report[:2000], flush=True)
                n += 1
                call(f, "report", {"task": task, "text": report[:20000]}, n)
        except (OSError, ConnectionError) as e:
            print(f"Lost fis ({e}); reconnecting", flush=True)
            s.close()
            time.sleep(2)


if __name__ == "__main__":
    main()
