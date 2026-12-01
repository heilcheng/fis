import { useState } from 'react'
import { Stage, Window, type Act } from '../kit'
import { FisFrame } from './FisFrame'
import { LiveGraph, type Graph } from './LiveGraph'
import './paper.css'

// A book from Goodreads into the vault, as fis does it: the book's page, File >
// Save Book to Vault, fis's notice in the sidebar, and the note it writes, word for
// word what fis wrote for this page, with the author as a link that joins the graph.
// The page is a Retina snapshot WebKit took inside fis.

type S = { menu: boolean; picked: boolean; notice: string; vault: boolean; joined: boolean }
const initial: S = { menu: false, picked: false, notice: '', vault: false, joined: false }
const SAVED = 'Saved “Thus Spoke Zarathustra” to Books in your vault'
const poster: S = { menu: false, picked: false, notice: SAVED, vault: true, joined: true }

const FILE = ['New Tab', 'New Window', 'New Private Tab', 'Open File…', 'Mark Up PDF', 'New Profile…', 'Open Location', 'Command Palette', 'Reopen Closed Tab', 'Close Tab', 'Close Window', 'Bookmark This Page', 'Save Book to Vault', 'Import Bookmarks…', 'Print…']

const GRAPH: Graph = {
  base: [
    ['Friedrich Nietzsche', 10], ['Beyond Good and Evil', 6], ['The Gay Science', 6], ['Übermensch', 7], ['Eternal recurrence', 6], ['Will to power', 6],
    ['Arthur Schopenhauer', 5], ['Existentialism', 6], ['Nihilism', 6], ['Amor fati', 5], ['Søren Kierkegaard', 5], ['Fyodor Dostoevsky', 5],
    ['Albert Camus', 5], ['Martin Heidegger', 4], ['Plato', 4], ['Stoicism', 4],
  ],
  links: [
    ['Friedrich Nietzsche', 'Beyond Good and Evil'], ['Friedrich Nietzsche', 'The Gay Science'], ['Friedrich Nietzsche', 'Übermensch'],
    ['Friedrich Nietzsche', 'Eternal recurrence'], ['Friedrich Nietzsche', 'Will to power'], ['Friedrich Nietzsche', 'Arthur Schopenhauer'],
    ['Friedrich Nietzsche', 'Nihilism'], ['Eternal recurrence', 'Amor fati'], ['Amor fati', 'Stoicism'], ['Nihilism', 'Existentialism'],
    ['Existentialism', 'Søren Kierkegaard'], ['Existentialism', 'Albert Camus'], ['Existentialism', 'Fyodor Dostoevsky'], ['Existentialism', 'Martin Heidegger'],
    ['Arthur Schopenhauer', 'Plato'],
  ],
  fresh: 'Thus Spoke Zarathustra',
  freshLinks: ['Friedrich Nietzsche'],
}

async function script(a: Act<S>) {
  await a.wait(1600)
  await a.move('file')
  await a.click()
  await a.set({ menu: true })
  await a.wait(500)
  await a.move('save-book')
  await a.wait(250)
  await a.click()
  await a.set({ picked: true })
  await a.wait(120)
  await a.set({ menu: false, notice: SAVED })
  await a.wait(900)
  await a.set({ vault: true })
  await a.wait(1300)
  await a.set({ joined: true })
  await a.move('rest')
  await a.wait(7000)
}

function Note() {
  return (
    <div className="fp-md">
      <div className="fp-md-file">fis / Books / Thus Spoke Zarathustra.md</div>
      <div className="fp-md-props fb-props">
        <span>title</span> Thus Spoke Zarathustra
        <br />
        <span>author</span> <a>Friedrich Nietzsche</a>
        <br />
        <span>pages</span> 327
        <br />
        <span>rating</span> 4.07
        <br />
        <span>status</span> to-read
        <br />
        <span>tags</span> <em>fis</em> <em>book</em>
      </div>
      <h4>Thus Spoke Zarathustra</h4>
      <p>
        By <a>Friedrich Nietzsche</a>, with Walter Kaufmann, Silvia Cecchini, Domenico Ciampoli.
      </p>
      <p>327 pages, rated 4.07 on Goodreads from 186397 ratings.</p>
      <p className="fb-h">Notes</p>
      <p>
        <a>Open on Goodreads</a>
      </p>
    </div>
  )
}

const REST = { wide: { x: 640, y: 560 }, compact: { x: 300, y: 650 } }

export function Book({ width }: { width: number }) {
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
        className="fp fb"
      >
        {(s, _rect, layout) => (
          <>
            <div className="fb-menubar" aria-hidden>
              <b>fis</b>
              <span data-target="file" data-cursor="pointer" data-open={s.menu || undefined}>
                File
              </span>
              <span>Edit</span>
              <span>View</span>
              <span>History</span>
              <span>Develop</span>
              <span>Tabs</span>
            </div>
            <div className="fb-menu" data-show={s.menu || undefined} aria-hidden>
              {FILE.map((item) =>
                item === 'Save Book to Vault' ? (
                  <span key={item} data-target="save-book" data-cursor="pointer" data-picked={s.picked || undefined}>
                    {item}
                  </span>
                ) : (
                  <span key={item}>{item}</span>
                ),
              )}
            </div>
            <FisFrame
              compact={layout === 'compact'}
              address="goodreads.com/book/show/51893.Thus_Spoke_Zarathustra"
              notice={s.notice}
              tabs={[
                { title: 'Thus Spoke Zarathustra by Friedrich Nietzsche', icon: 'goodreads.com', on: true },
                { title: 'How to fix your entire life in 1 day', icon: 'letters.thedankoe.com' },
                { title: 'attention.pdf', file: true },
              ]}
            >
              <div className="fb-page">
                <img src="./shots/page-zarathustra.jpg" alt="Thus Spoke Zarathustra on Goodreads, open in fis" draggable={false} />
              </div>
            </FisFrame>
            <Window title="Obsidian" className="fp-vault" data-show={s.vault || undefined} data-big={s.joined || undefined}>
              <div className="fp-vault-body">
                <Note />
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
