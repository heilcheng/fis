import { useState } from 'react'
import { Stage, type Act } from '../kit'
import { FisFrame } from './FisFrame'
import results from './amazon.json'
import './paper.css'

// A personal agent using fis. You ask Grok Bot, in its own window, to compare Kindle
// Paperwhite prices on Amazon. It calls fis's tools: fis opens Amazon in the Agent
// profile, where you watch it, reads the page, and Grok Bot answers with what it read
// and files the report into your vault with fis_report. The Amazon page is a Retina
// snapshot WebKit took inside fis, and the listings and prices in the answer were read
// from that same page by fis's read script. The chat window is drawn in the style of
// the Grok Bot app with demo content only; the conversation itself is an illustration.

type Item = { title: string; price: string; box: { left: number; top: number; width: number; height: number } }
const ITEMS = (results as { items: Item[] }).items
const ASK = 'Compare Kindle Paperwhite prices on Amazon for me'
const CALLS = [
  { tool: 'fis_open', detail: 'amazon.com/s?k=kindle+paperwhite' },
  { tool: 'fis_read', detail: `${(results as { count: number }).count} links, buttons and fields` },
  { tool: 'fis_report', detail: 'saved to your vault' },
]

type S = { typed: string; sent: boolean; calls: number; page: boolean; reading: number; answer: boolean }
const initial: S = { typed: '', sent: false, calls: 0, page: false, reading: -1, answer: false }
const poster: S = { typed: '', sent: true, calls: CALLS.length, page: true, reading: -1, answer: true }

async function script(a: Act<S>) {
  await a.wait(800)
  await a.move('chat-input')
  await a.click()
  await a.type('typed', ASK, { interval: 26 })
  await a.wait(250)
  await a.key('enter')
  await a.set({ sent: true, typed: '' })
  await a.wait(900)
  await a.set({ calls: 1, page: true })
  await a.wait(1500)
  await a.set({ calls: 2 })
  for (let i = 0; i < ITEMS.length; i++) {
    await a.set({ reading: i })
    await a.wait(650)
  }
  await a.set({ reading: -1, answer: true, calls: 3 })
  await a.move('rest')
  await a.wait(7500)
}

function Grok({ s }: { s: S }) {
  return (
    <div className="gk">
      <aside className="gk-side">
        <div className="gk-me">
          <img src="./agents/grok-bot.png" alt="" />
          <b>Grok Bot</b>
        </div>
        <small>Bots</small>
        <div className="gk-bot" data-on>
          <i style={{ background: '#ff9f0a' }} />
          <div>
            <b>Shopping helper</b>
            <span>Uses fis</span>
          </div>
        </div>
        <div className="gk-bot">
          <i style={{ background: '#5e5ce6' }} />
          <div>
            <b>Reading list</b>
            <span>Obsidian</span>
          </div>
        </div>
        <div className="gk-bot">
          <i style={{ background: '#30d158' }} />
          <div>
            <b>Research</b>
            <span>Papers</span>
          </div>
        </div>
      </aside>
      <div className="gk-chat">
        <div className="gk-head">
          <span>Shopping helper</span>
          <em>fis connected</em>
        </div>
        <div className="gk-log">
          {s.sent && <div className="gk-me-msg">{ASK}</div>}
          {s.calls > 0 && (
            <div className="gk-calls">
              {CALLS.slice(0, s.calls).map((c) => (
                <span key={c.tool} className="gk-call">
                  <b>{c.tool}</b> {c.detail}
                </span>
              ))}
            </div>
          )}
          {s.answer && (
            <div className="gk-answer">
              <p>On Amazon, read through fis just now:</p>
              <ul>
                {ITEMS.map((it) => (
                  <li key={it.title}>
                    <span>{it.title}</span>
                    <b>{it.price}</b>
                  </li>
                ))}
              </ul>
              <p>The 16GB on its own shows as currently unavailable, so the Signature Edition is the one you can order now.</p>
              <p className="gk-saved">
                <img src="./agents/obsidian.png" alt="" /> Saved to your vault, fis / Agents
              </p>
            </div>
          )}
        </div>
        <div className="gk-input" data-target="chat-input" data-cursor="ibeam">
          {s.typed || <span>Message Shopping helper</span>}
          {!s.sent && s.typed && <i className="gk-caret" />}
        </div>
      </div>
    </div>
  )
}

const REST = { wide: { x: 640, y: 560 }, compact: { x: 300, y: 700 } }

export function AgentRun({ width }: { width: number }) {
  const [run, setRun] = useState(0)
  const wide = Math.max(760, width)
  return (
    <div className="fr-host">
      <Stage<S>
        key={run}
        width={wide}
        height={600}
        compact={{ below: 760, width: 358, height: 820 }}
        initial={initial}
        poster={poster}
        play="once"
        script={script}
        cursor={{ at: REST }}
        keys={{ wide: 'bottom', compact: 'bottom' }}
        className="fp fr-run"
      >
        {(s, _rect, layout) => (
          <>
            <Grok s={s} />
            <FisFrame
              compact={layout === 'compact'}
              address={s.page ? 'amazon.com/s?k=kindle+paperwhite' : 'Search or enter address'}
              reader="hidden"
              notice={s.answer ? 'Grok Bot finished, and the report is in your vault' : s.calls >= 2 ? 'Agent: reading the page' : s.page ? 'Agent: opened amazon.com' : s.sent ? 'An agent connected' : ''}
              group="Agent"
              above={['Personal', 'Work']}
              tabs={s.page ? [{ title: 'Amazon.com : kindle paperwhite', icon: 'amazon.com', on: true }] : []}
            >
              <div className="rn-page" data-show={s.page || undefined}>
                <img src="./shots/page-amazon.jpg" alt="Amazon search results for Kindle Paperwhite, open in fis's Agent profile" draggable={false} />
                {ITEMS.map((it, i) => (
                  <span
                    key={it.title}
                    className="rn-look"
                    data-on={s.reading === i || undefined}
                    style={{ left: `${it.box.left}%`, top: `${it.box.top}%`, width: `${it.box.width}%`, height: `${it.box.height}%` }}
                  />
                ))}
              </div>
            </FisFrame>
            <span data-target="rest" style={{ position: 'absolute', left: REST[layout].x, top: REST[layout].y }} />
          </>
        )}
      </Stage>
      <button className="fr-replay" onClick={() => setRun((n) => n + 1)}>
        Play again
      </button>
      <p className="rn-caption">The Amazon page is a capture from fis, and the prices were read from it. The chat is an illustration of an agent using fis.</p>
    </div>
  )
}
