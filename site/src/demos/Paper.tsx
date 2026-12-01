import { useLayoutEffect, useRef, useState } from 'react'
import { Stage, Window, type Act } from '../kit'
import { FisFrame } from './FisFrame'
import { LiveGraph, type Graph } from './LiveGraph'
import './paper.css'

// Reading a paper in fis, start to finish, the way the app does it: the PDF opens
// in a tab, Shift-Command-E lays PDFKit over it, a sentence is selected and
// highlighted, a note goes on the page, and Done writes the marks into the PDF
// and the same marks into the Obsidian vault as a note, where its links join the
// graph. The page is the real first page of the paper, rendered by PDFKit, and the
// highlight sits on the real lines (their bounds come from PDFKit too).

type View = 'fit' | 'zoom'
type S = {
  view: View
  bar: boolean
  sel: number
  marked: boolean
  sheet: boolean
  note: string
  pinned: boolean
  notice: string
  vault: boolean
  joined: boolean
}
const initial: S = { view: 'fit', bar: false, sel: 0, marked: false, sheet: false, note: '', pinned: false, notice: '', vault: false, joined: false }
const NOTE = 'No recurrence at all: every token attends to every other in one step, so training runs in parallel. [[Self-attention]] [[Recurrent neural network]]'
const QUOTE = 'based solely on attention mechanisms, dispensing with recurrence and convolutions entirely'
const poster: S = { view: 'fit', bar: true, sel: 0, marked: true, sheet: false, note: NOTE, pinned: true, notice: 'Saved the marks into the PDF', vault: true, joined: true }

// Lines on page one, in PDF points from the bottom left, from PDFSelection.bounds.
const PAGE = { w: 612, h: 792 }
const L1 = { x: 143.9, y: 325.2, w: 324.3, h: 8.9 }
const L2 = { x: 143.9, y: 314.3, w: 33.6, h: 8.9 }
// fis puts a note 36 points in from the top left of the page in view, 220 by 60.
const PIN = { x: 36, y: PAGE.h - 96, w: 220, h: 60 }
const box = (r: { x: number; y: number; w: number; h: number }) => ({
  left: `${(r.x / PAGE.w) * 100}%`,
  top: `${((PAGE.h - r.y - r.h) / PAGE.h) * 100}%`,
  width: `${(r.w / PAGE.w) * 100}%`,
  height: `${(r.h / PAGE.h) * 100}%`,
})

const GRAPH: Graph = {
  base: [
    ['Self-attention', 10], ['Transformer', 9], ['Recurrent neural network', 7], ['Sequence to sequence', 6], ['Encoder-decoder', 6],
    ['Machine translation', 6], ['Convolutional neural network', 5], ['Positional encoding', 5], ['Word embedding', 5], ['BERT', 6],
    ['GPT', 6], ['BLEU', 4], ['Softmax', 4], ['Layer normalization', 4], ['Residual connection', 4], ['Beam search', 4], ['LSTM', 5],
  ],
  links: [
    ['Transformer', 'Self-attention'], ['Transformer', 'Encoder-decoder'], ['Transformer', 'Positional encoding'], ['Transformer', 'Layer normalization'],
    ['Transformer', 'Residual connection'], ['Transformer', 'BERT'], ['Transformer', 'GPT'], ['Self-attention', 'Softmax'], ['Encoder-decoder', 'Sequence to sequence'],
    ['Sequence to sequence', 'Recurrent neural network'], ['Sequence to sequence', 'Machine translation'], ['Machine translation', 'BLEU'], ['Machine translation', 'Beam search'],
    ['Recurrent neural network', 'LSTM'], ['Convolutional neural network', 'Sequence to sequence'], ['Word embedding', 'Positional encoding'], ['BERT', 'Word embedding'],
  ],
  fresh: 'attention',
  freshLinks: ['Self-attention', 'Recurrent neural network'],
}

async function script(a: Act<S>) {
  await a.wait(1400)
  await a.set({ view: 'zoom' })
  await a.wait(1100)
  await a.key('shift+cmd+e')
  await a.set({ bar: true })
  await a.wait(700)
  const one = a.rect('l1')
  const two = a.rect('l2')
  const start = { x: one.x + 1, y: one.y + one.height / 2 }
  const end1 = { x: one.x + one.width, y: one.y + one.height / 2 }
  const end = { x: two.x + two.width, y: two.y + two.height / 2 }
  await a.move(start)
  await a.wait(150)
  // Across the first line, then down to the end of "entirely" on the next.
  const path = (t: number) => (t < 0.8 ? { x: start.x + (end1.x - start.x) * (t / 0.8), y: start.y } : { x: end1.x + (end.x - end1.x) * ((t - 0.8) / 0.2), y: end1.y + (end.y - end1.y) * ((t - 0.8) / 0.2) })
  await a.drag(end, (_at, _from, t) => a.put({ sel: t }), { duration: 1500, path })
  await a.wait(250)
  await a.move('highlight')
  await a.click()
  await a.set({ marked: true, sel: 0 })
  await a.wait(600)
  await a.move('notebtn')
  await a.click()
  await a.set({ sheet: true })
  await a.wait(300)
  await a.type('note', NOTE, { interval: 22 })
  await a.wait(300)
  await a.move('ok')
  await a.click()
  await a.set({ sheet: false, pinned: true, view: 'fit' })
  await a.wait(1300)
  await a.move('done')
  await a.click()
  await a.set({ bar: false, notice: 'Saved the marks into the PDF' })
  await a.wait(700)
  await a.set({ vault: true })
  await a.wait(1200)
  await a.set({ joined: true })
  await a.move('rest')
  await a.wait(7000)
}

/** Where the page sits in the card: the whole page, or the abstract filling the card. */
function usePlace(card: React.RefObject<HTMLDivElement | null>, view: View) {
  const [size, setSize] = useState({ w: 0, h: 0 })
  useLayoutEffect(() => {
    const el = card.current
    if (!el) return
    const read = () => setSize({ w: el.clientWidth, h: el.clientHeight })
    read()
    const ro = new ResizeObserver(read)
    ro.observe(el)
    return () => ro.disconnect()
  }, [card])
  const pad = 14
  const pw = Math.max(1, size.w - pad * 2)
  const ph = (pw * PAGE.h) / PAGE.w
  if (view === 'zoom') {
    const s = 1.75
    const fx = 0.5
    const fy = (PAGE.h - 345) / PAGE.h
    return { width: pw, transform: `translate(${size.w / 2 - pad - s * fx * pw}px, ${size.h / 2 - pad - s * fy * ph}px) scale(${s})` }
  }
  const s = Math.min(1, (size.h - pad * 2) / ph)
  return { width: pw, transform: `translate(${(pw - pw * s) / 2}px, 0px) scale(${s})` }
}

function Fis({ s, compact }: { s: S; compact: boolean }) {
  const card = useRef<HTMLDivElement>(null)
  const place = usePlace(card, s.view)
  const selOne = Math.min(1, s.sel / 0.8)
  const selTwo = s.sel > 0.8 ? (s.sel - 0.8) / 0.2 : 0
  return (
    <FisFrame
      compact={compact}
      card={card}
      address="attention.pdf"
      reader="hidden"
      notice={s.notice}
      tabs={[
        { title: 'attention.pdf', file: true, on: true },
        { title: 'Transformer (deep learning)', icon: 'en.wikipedia.org' },
        { title: 'Thus Spoke Zarathustra by Friedrich Nietzsche', icon: 'goodreads.com' },
      ]}
    >
        <div className="fp-page" style={{ width: place.width, transform: place.transform }}>
          <img src="./shots/attention-p1.jpg" alt="The first page of Attention Is All You Need, open in fis" draggable={false} />
          <span className="fp-line" data-target="l1" style={box(L1)}>
            <i className="fp-sel" style={{ transform: `scaleX(${selOne})` }} />
            <i className="fp-hl" data-on={s.marked || undefined} />
          </span>
          <span className="fp-line" data-target="l2" style={box(L2)}>
            <i className="fp-sel" style={{ transform: `scaleX(${selTwo})` }} />
            <i className="fp-hl" data-on={s.marked || undefined} style={{ transitionDelay: '120ms' }} />
          </span>
          <span className="fp-pin" data-on={s.pinned || undefined} style={box(PIN)}>
            <span>{NOTE}</span>
          </span>
        </div>
        <div className="fp-tools" data-show={s.bar || undefined}>
          <b data-target="highlight" data-cursor="pointer">Highlight</b>
          <span>Underline</span>
          <span data-target="notebtn" data-cursor="pointer">Note</span>
          <span>Save</span>
          <span data-target="done" data-cursor="pointer">Done</span>
        </div>
        <div className="fp-sheet" data-show={s.sheet || undefined}>
          <b>Add a note</b>
          <small>It is placed at the top of the page in view.</small>
          <div className="fp-field">
            {s.note}
            {s.sheet && <i className="fp-caret" />}
          </div>
          <div className="fp-buttons">
            <span>Cancel</span>
            <span className="fp-ok" data-target="ok" data-cursor="pointer">
              OK
            </span>
          </div>
        </div>
    </FisFrame>
  )
}

function Note({ s, compact }: { s: S; compact: boolean }) {
  const text = compact ? 'No recurrence at all: every token attends to every other in one step.' : NOTE.replace(/\s*\[\[.*$/, '')
  return (
    <div className="fp-md">
      <div className="fp-md-file">fis / attention.md</div>
      <div className="fp-md-props">
        <span>source</span> file:///…/attention.pdf
        <br />
        <span>tags</span> <em>fis</em> <em>pdf</em>
      </div>
      <h4>attention</h4>
      <blockquote>
        <mark>{QUOTE}</mark>
        <br />
        <i>Page 1</i>
      </blockquote>
      <p>
        {text} <a>Self-attention</a> <a>Recurrent neural network</a>
      </p>
      <p>
        <i>Note on page 1</i>
      </p>
      {s.joined && <div className="fp-md-glow" />}
    </div>
  )
}

const REST = { wide: { x: 640, y: 560 }, compact: { x: 300, y: 650 } }

export function Paper({ width }: { width: number }) {
  const [run, setRun] = useState(0)
  const wide = Math.max(760, width)
  return (
    <div className="fr-host">
      <Stage<S>
        key={run}
        width={wide}
        height={640}
        compact={{ below: 760, width: 358, height: 720 }}
        initial={initial}
        poster={poster}
        play="once"
        script={script}
        cursor={{ at: REST }}
        keys={{ wide: 'bottom', compact: 'bottom' }}
        className="fp"
      >
        {(s, _rect, layout) => (
          <>
            <Fis s={s} compact={layout === 'compact'} />
            <Window title="Obsidian" className="fp-vault" data-show={s.vault || undefined} data-big={s.joined || undefined}>
              <div className="fp-vault-body">
                <Note s={s} compact={layout === 'compact'} />
                <div className="fp-graph">
                  <LiveGraph joined={s.joined} graph={GRAPH} />
                </div>
              </div>
            </Window>
            <span data-target="rest" style={{ position: 'absolute', left: REST[layout].x, top: REST[layout].y }} />
          </>
        )}
      </Stage>
      <button className="fr-replay" onClick={() => setRun((n) => n + 1)}>
        Play again
      </button>
    </div>
  )
}
