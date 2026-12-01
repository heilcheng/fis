import { useState } from 'react'
import { Stage, Window, type Act } from '../kit'
import { FisFrame } from './FisFrame'
import { LiveGraph, type Graph } from './LiveGraph'
import './paper.css'

// An essay in reading mode, as fis does it: the page as the site serves it, the
// book button, the same page as a quiet column, a line highlighted with a note,
// and the note fis writes into the Obsidian vault joining the graph. Both pages
// are Retina snapshots WebKit took inside fis; only the opening is shown, and the
// rest fades out, since the essay is Dan Koe's.

type S = { reader: boolean; sel: number; marked: boolean; editor: boolean; note: string; vault: boolean; joined: boolean }
const initial: S = { reader: false, sel: 0, marked: false, editor: false, note: '', vault: false, joined: false }
const QUOTE = 'You’re probably going to quit your new years resolution.'
const NOTE = 'Goals fail when they are borrowed. Write the anti-vision first. [[Identity]] [[Habits]]'
const poster: S = { reader: true, sel: 0, marked: true, editor: false, note: NOTE, vault: true, joined: true }
const TITLE = 'How to fix your entire life in 1 day'

// Where that first line sits in fis's reading view, as a share of the snapshot.
const LINE = { left: '14.4%', top: '28.1%', width: '52.6%', height: '3.6%' }

const GRAPH: Graph = {
  base: [
    ['Identity', 10], ['Habits', 9], ['Goals', 7], ['Anti-vision', 6], ['Status games', 5], ['Discipline', 6], ['Motivation', 5],
    ['Meaning', 6], ['Deep work', 5], ['Attention', 6], ['Stoicism', 5], ['Atomic Habits', 5], ['Self-image', 5], ['Journaling', 4],
    ['Environment design', 4], ['Dopamine', 4],
  ],
  links: [
    ['Identity', 'Self-image'], ['Identity', 'Habits'], ['Habits', 'Atomic Habits'], ['Habits', 'Environment design'], ['Habits', 'Discipline'],
    ['Goals', 'Anti-vision'], ['Goals', 'Motivation'], ['Motivation', 'Dopamine'], ['Status games', 'Meaning'], ['Meaning', 'Stoicism'],
    ['Deep work', 'Attention'], ['Attention', 'Dopamine'], ['Journaling', 'Self-image'], ['Discipline', 'Stoicism'], ['Goals', 'Identity'],
  ],
  fresh: TITLE,
  freshLinks: ['Identity', 'Habits'],
}

async function script(a: Act<S>) {
  await a.wait(1600)
  await a.move('book')
  await a.wait(200)
  await a.click()
  await a.set({ reader: true })
  await a.wait(1400)
  const line = a.rect('line')
  await a.move({ x: line.x + 1, y: line.y + line.height / 2 })
  await a.wait(150)
  await a.drag({ x: line.x + line.width, y: line.y + line.height / 2 }, (_at, _from, t) => a.put({ sel: t }), { duration: 1100 })
  await a.wait(200)
  await a.set({ marked: true, sel: 0, editor: true })
  await a.wait(350)
  await a.type('note', NOTE, { interval: 24 })
  await a.wait(300)
  await a.move('save')
  await a.click()
  await a.set({ editor: false })
  await a.wait(500)
  await a.set({ vault: true })
  await a.wait(1200)
  await a.set({ joined: true })
  await a.move('rest')
  await a.wait(7000)
}

function Note({ compact }: { compact: boolean }) {
  return (
    <div className="fp-md">
      <div className="fp-md-file">fis / {TITLE}.md</div>
      <div className="fp-md-props">
        <span>source</span> letters.thedankoe.com/p/how-to-fix-your-entire-life-in-1
        <br />
        <span>tags</span> <em>fis</em> <em>highlights</em>
      </div>
      <h4>{TITLE}</h4>
      <blockquote>
        <mark>{QUOTE}</mark>
      </blockquote>
      <p>
        {compact ? 'Goals fail when they are borrowed.' : 'Goals fail when they are borrowed. Write the anti-vision first.'} <a>Identity</a> <a>Habits</a>
      </p>
      <p>
        <a>Open the page</a>
      </p>
    </div>
  )
}

const REST = { wide: { x: 640, y: 560 }, compact: { x: 300, y: 650 } }

export function Article({ width }: { width: number }) {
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
        className="fp fa"
      >
        {(s, _rect, layout) => (
          <>
            <FisFrame
              compact={layout === 'compact'}
              address="letters.thedankoe.com/p/how-to-fix-your-entire-life-in-1"
              reader={s.reader}
              tabs={[
                { title: TITLE, icon: 'letters.thedankoe.com', on: true },
                { title: 'Thus Spoke Zarathustra by Friedrich Nietzsche', icon: 'goodreads.com' },
                { title: 'attention.pdf', file: true },
              ]}
            >
              <div className="fa-pages" data-reader={s.reader || undefined}>
                <img className="fa-served" src="./shots/page-dankoe.jpg" alt="The essay as the site serves it, open in fis" draggable={false} />
                <div className="fa-read">
                  <img src="./shots/page-dankoe-reading.jpg" alt="The same essay in fis reading mode" draggable={false} />
                  <span className="fa-line" data-target="line" data-cursor="ibeam" style={LINE}>
                    <i className="fp-sel" style={{ transform: `scaleX(${s.sel})` }} />
                    <i className="fp-hl" data-on={s.marked || undefined} />
                  </span>
                </div>
              </div>
              <div className="fa-editor" data-show={s.editor || undefined}>
                <div className="fa-row">
                  <div className="fa-swatches" aria-hidden>
                    <i data-c="yellow" data-on /> <i data-c="green" /> <i data-c="blue" /> <i data-c="pink" />
                  </div>
                  <span className="fa-remove">Remove</span>
                </div>
                <div className="fa-field">
                  {s.note || <span className="fa-placeholder">Add a note</span>}
                  {s.editor && <i className="fp-caret" />}
                </div>
                <span className="fa-save" data-target="save" data-cursor="pointer">
                  Done
                </span>
              </div>
            </FisFrame>
            <Window title="Obsidian" className="fp-vault" data-show={s.vault || undefined} data-big={s.joined || undefined}>
              <div className="fp-vault-body">
                <Note compact={layout === 'compact'} />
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
