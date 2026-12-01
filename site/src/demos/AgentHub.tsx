import { useEffect, useRef, useState } from 'react'
import { siHuggingface, siOllama } from 'simple-icons'

// Your agents on one side, your vault on the other, fis in between. Each agent's line
// lights up in turn and a pulse runs through fis into Obsidian: the agent browses in
// fis's Agent profile, and what it found is written into the vault, next to the
// highlights, PDF marks and books fis already keeps there.

type Agent = { name: string; img?: string; path?: string; hex?: string }
const AGENTS: Agent[] = [
  { name: 'Grok Bot', img: './agents/grok-bot.png' },
  { name: 'Muse', img: './agents/muse.png' },
  { name: 'Claude Code', img: './agents/claude.png' },
  { name: 'Codex', img: './agents/codex.png' },
  { name: 'Antigravity', img: './agents/antigravity.png' },
  { name: 'Ollama', path: siOllama.path, hex: '0a0a0a' },
  { name: 'Hugging Face', path: siHuggingface.path, hex: siHuggingface.hex },
]
const KEPT = ['Agent reports', 'Highlights', 'PDF marks', 'Books']

function Mark({ a }: { a: Agent }) {
  if (a.img) return <img src={a.img} alt="" />
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d={a.path} fill={`#${a.hex}`} />
    </svg>
  )
}

export function AgentHub() {
  const [on, setOn] = useState(0)
  const [seen, setSeen] = useState(false)
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const el = ref.current
    if (!el) return
    const io = new IntersectionObserver(([e]) => setSeen(e.isIntersecting), { threshold: 0.3 })
    io.observe(el)
    return () => io.disconnect()
  }, [])
  useEffect(() => {
    if (!seen || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const t = window.setInterval(() => setOn((n) => (n + 1) % AGENTS.length), 1900)
    return () => clearInterval(t)
  }, [seen])

  // Lines are drawn in a 1000 by 420 box that stretches with the hub.
  const rows = AGENTS.length
  const y = (i: number, n: number) => 40 + (i * 340) / (n - 1)
  return (
    <div className="hub" ref={ref} data-seen={seen || undefined}>
      <svg className="hub-lines" viewBox="0 0 1000 420" preserveAspectRatio="none" aria-hidden>
        <defs>
          <linearGradient id="hub-glow" x1="0" x2="1">
            <stop offset="0" stopColor="#0a84ff" stopOpacity="0" />
            <stop offset="0.5" stopColor="#0a84ff" />
            <stop offset="1" stopColor="#7f6df2" />
          </linearGradient>
        </defs>
        {AGENTS.map((a, i) => (
          <path key={a.name} className="hub-line" data-on={i === on || undefined} d={`M 210 ${y(i, rows)} C 340 ${y(i, rows)}, 370 210, 452 210`} pathLength={1} />
        ))}
        {KEPT.map((k, i) => (
          <path key={k} className="hub-line hub-line--out" data-on={i === 0 || undefined} d={`M 552 210 C 640 210, 660 ${y(i, KEPT.length) * 0.6 + 84}, 790 ${y(i, KEPT.length) * 0.6 + 84}`} pathLength={1} />
        ))}
        <path key={`in-${on}`} className="hub-pulse" d={`M 210 ${y(on, rows)} C 340 ${y(on, rows)}, 370 210, 452 210`} pathLength={1} />
        <path key={`out-${on}`} className="hub-pulse hub-pulse--out" d={`M 552 210 C 640 210, 660 ${y(0, KEPT.length) * 0.6 + 84}, 790 ${y(0, KEPT.length) * 0.6 + 84}`} pathLength={1} />
      </svg>
      <ul className="hub-agents">
        {AGENTS.map((a, i) => (
          <li key={a.name} data-on={i === on || undefined} style={{ top: y(i, rows) - 21 }}>
            <span className="hub-icon">
              <Mark a={a} />
            </span>
            {a.name}
          </li>
        ))}
      </ul>
      <div className="hub-fis">fis</div>
      <div className="hub-vault">
        <span className="hub-icon hub-icon--big">
          <img src="./agents/obsidian.png" alt="" />
        </span>
        <b>Your Obsidian vault</b>
        <ul>
          {KEPT.map((k, i) => (
            <li key={k} data-on={i === 0 || undefined} style={{ top: y(i, KEPT.length) * 0.6 + 84 - 12 }}>
              {k}
            </li>
          ))}
        </ul>
      </div>
    </div>
  )
}
