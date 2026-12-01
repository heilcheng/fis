# Agents in fis

fis can be used by AI agents: Claude Code, Codex, Antigravity, and local agents built on Ollama or Hugging Face. They open pages, read them, click and type, the way you would, in front of you. I built it so a coding agent can check the web app it is making, and so an agent can look through mail or a dashboard you are signed in to, without handing it your everyday browser.

## Turning it on

Settings, Agents, "Let AI agents use fis". It is off until you turn it on.

Then use one of the buttons there. Each copies a setup with your token:

- **Copy for Claude Code** copies `claude mcp add fis --env FIS_AGENT_TOKEN=... -- python3 ".../fis.app/Contents/Resources/fis-mcp.py"`. Paste it in Terminal.
- **Copy for Codex** copies the same with `codex mcp add`.
- **Copy MCP JSON** copies an `mcpServers` entry for any agent that reads MCP settings from a file, such as Antigravity, Cursor, or a local harness (Hugging Face smolagents can load MCP tools, and so can most Ollama front ends).

The bridge, `fis-mcp.py`, ships inside the app and needs nothing but Python 3.

## Giving an agent a task

You do not have to drive the agent from a terminal. In fis, File, Ask an Agent (Shift-Command-A), and say what you want done, as you would to a person: "Compare the price of the Kindle Paperwhite on Amazon and Best Buy." fis queues the task. A small runner that ships in the app, `fis-agent-runner.py`, waits for tasks, starts your agent once per task with the task as its prompt, and sends its answer back. fis shows the report with a Copy button, and the agent's tabs stay in the Agent profile for you to look at.

Settings, Agents has a button that copies the runner command for Claude Code (`claude -p`), for Codex (`codex exec`), or for any other agent: a local model harness, a bot, anything that takes a prompt as its last argument and prints its answer. Start it once in Terminal and leave it running. The runner tells the agent to use fis's tools, never to buy, sign in or send anything, and to finish with a short report.

Agents already connected over MCP can take tasks themselves too, with `fis_wait_task` and `fis_report`.

## What an agent can do

| Tool | What it does |
|---|---|
| `fis_tabs` | Lists the agent's tabs |
| `fis_open` | Opens an address in a new agent tab |
| `fis_goto` | Goes to an address in an agent tab |
| `fis_read` | The page's address, title and text, with every link, button and field numbered |
| `fis_click` | Clicks item n from the last read |
| `fis_type` | Types into field n, and can send the form |
| `fis_scroll`, `fis_back`, `fis_close` | What they say |
| `fis_snapshot` | A picture of the page, for agents that can see |
| `fis_eval` | Runs JavaScript, only on local development servers such as `http://localhost:3000` |
| `fis_wait_task`, `fis_report` | Take a task you gave in fis, and report back |

## What it cannot do

- **Reach your own tabs.** An agent sees only the Agent profile, which fis makes the first time it is needed. It has its own cookies and logins. Sign in to mail or anything else there yourself, once, if you want an agent to use it. Personal, Work, your other profiles and private tabs are out of reach, and asking for one of their tabs is refused.
- **Work unseen.** Each action brings the agent's tab to the front, and the sidebar says what it is doing: "Agent: clicking item 12".
- **Be reached from elsewhere.** fis listens on 127.0.0.1 only. A connection must send your token before anything else, and fis drops anything that does not, including a web page trying to talk to the port. A new token, from Settings, locks out every agent set up with the old one.
- **Run its own scripts on the web.** Arbitrary JavaScript runs only on localhost pages. Elsewhere an agent reads, clicks and types like a person.
- **See your passwords.** Password fields are listed as "password field", without their contents.

Downloads, camera, microphone and other permission prompts still come to you.

## The protocol

For agents that do not speak MCP: connect to 127.0.0.1:47836, send `FIS-AGENT <token>` on the first line, then one JSON object per line, such as `{"id": 1, "method": "read", "params": {"tab": 12}}`. Each answer is one JSON line with the same `id`. The methods are the tool names without `fis_`.
