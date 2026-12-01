import { BookOpen, ChevronDown, ChevronLeft, ChevronRight, Download, FileText, Folder, Moon, PanelLeft, Plus, Puzzle, RotateCw, Search, Settings, Shield, Star, X } from 'lucide-react'
import { useEffect, useState } from 'react'

// fis, drawn as vectors so it stays sharp at any size, around real pages:
// Retina snapshots WebKit took inside fis, and a real paper rendered from its PDF.
// The sidebar matches the app: address field, favourites with each site's own
// icon, tabs grouped by profile, the footer capsule.

type Scene = 'browse' | 'split' | 'read'
const SCENES: { key: Scene; label: string }[] = [
  { key: 'browse', label: 'Browsing' },
  { key: 'split', label: 'Split view' },
  { key: 'read', label: 'Reading mode' },
]
const FAVS = ['news.ycombinator.com', 'x.com', 'chatgpt.com', 'github.com', 'youtube.com', 'mail.google.com', 'wikipedia.org', 'reddit.com']

type Tab = { id: string; icon?: string; file?: boolean; title: string }
const PERSONAL: Tab[] = [
  { id: 'nietzsche', icon: 'goodreads.com', title: 'Thus Spoke Zarathustra by Friedrich Nietzsche' },
  { id: 'essay', icon: 'letters.thedankoe.com', title: 'How to fix your entire life in 1 day' },
  { id: 'transformer', icon: 'en.wikipedia.org', title: 'Transformer (deep learning) - Wikipedia' },
  { id: 'paper', file: true, title: 'attention.pdf' },
]
const WORK: Tab[] = [
  { id: 'pdfkit', icon: 'developer.apple.com', title: 'PDFKit | Apple Developer Documentation' },
  { id: 'rust', icon: 'github.com', title: 'GitHub - rust-lang/rust' },
]

const ADDRESS: Record<Scene, string> = {
  browse: 'goodreads.com/book/show/51893.Thus_Spoke_Zarathustra',
  split: 'attention.pdf',
  read: 'letters.thedankoe.com/p/how-to-fix-your-entire-life-in-1',
}

function Row({ tab, on }: { tab: Tab; on: 'front' | 'pair' | undefined }) {
  return (
    <div className="fw-tab" data-on={on}>
      {tab.file ? <FileText size={14} strokeWidth={1.8} className="fw-file" /> : <img src={`./icons/${tab.icon}.png`} alt="" />}
      <span>{tab.title}</span>
    </div>
  )
}

export function Shots({ still }: { still?: Scene } = {}) {
  const [i, setI] = useState(still ? SCENES.findIndex((x) => x.key === still) : 0)
  const [hold, setHold] = useState(!!still)
  useEffect(() => {
    if (hold || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const t = window.setInterval(() => setI((n) => (n + 1) % SCENES.length), 4600)
    return () => clearInterval(t)
  }, [hold])
  const scene = SCENES[i].key
  const front = scene === 'split' ? 'paper' : scene === 'read' ? 'essay' : 'nietzsche'
  const pair = scene === 'split' ? 'transformer' : undefined
  const on = (id: string) => (id === front ? 'front' : id === pair ? 'pair' : undefined)

  return (
    <div className="shots">
      <div className="fw" data-scene={scene}>
        <aside className="fw-side">
          <div className="fw-bar">
            <span className="fw-lights">
              <i /> <i /> <i />
            </span>
            <PanelLeft size={16} strokeWidth={1.6} />
            <span className="fw-nav">
              <ChevronLeft size={16} strokeWidth={1.6} />
              <ChevronRight size={16} strokeWidth={1.6} />
              <RotateCw size={14} strokeWidth={1.8} />
            </span>
          </div>
          <div className="fw-address">
            <Search size={13} strokeWidth={2} />
            <span className="fw-url">{ADDRESS[scene]}</span>
            <BookOpen size={13} strokeWidth={2} className={scene === 'read' ? 'fw-on' : undefined} />
            <Star size={13} strokeWidth={2} />
            <Shield size={13} strokeWidth={2} />
          </div>
          <div className="fw-favs">
            {FAVS.map((f) => (
              <span key={f}>
                <img src={`./icons/${f}.png`} alt="" />
              </span>
            ))}
          </div>
          <div className="fw-new">
            <Plus size={14} strokeWidth={1.8} /> New tab <kbd>⌘T</kbd>
          </div>
          <div className="fw-group">
            <div className="fw-head">
              <Folder size={14} strokeWidth={1.8} /> Personal <ChevronDown size={12} strokeWidth={2} />
              <span className="fw-count">4</span>
              <Plus size={14} strokeWidth={1.8} />
            </div>
            {PERSONAL.map((t) => (
              <Row key={t.id} tab={t} on={on(t.id)} />
            ))}
          </div>
          <div className="fw-group">
            <div className="fw-head">
              <Folder size={14} strokeWidth={1.8} /> Work <ChevronDown size={12} strokeWidth={2} />
              <span className="fw-count">2</span>
              <Plus size={14} strokeWidth={1.8} />
            </div>
            {WORK.map((t) => (
              <Row key={t.id} tab={t} on={on(t.id)} />
            ))}
          </div>
          <div className="fw-foot">
            <span>6 live · 0 asleep</span>
            <span className="fw-capsule">
              <Settings size={13} strokeWidth={1.8} />
              <Download size={13} strokeWidth={1.8} />
              <Shield size={13} strokeWidth={1.8} />
              <Puzzle size={13} strokeWidth={1.8} />
              <Moon size={13} strokeWidth={1.8} />
            </span>
          </div>
        </aside>
        <div className="fw-card">
          <div className="fw-page fw-page--browse" data-show={scene === 'browse' || undefined}>
            <img src="./shots/page-zarathustra.jpg" alt="Thus Spoke Zarathustra on Goodreads, open in fis" />
          </div>
          <div className="fw-page fw-page--read" data-show={scene === 'read' || undefined}>
            <img src="./shots/page-dankoe-reading.jpg" alt="Dan Koe's essay How to fix your entire life in 1 day in fis reading mode" />
          </div>
          <div className="fw-split" data-show={scene === 'split' || undefined}>
            <div className="fw-half fw-half--paper" data-front>
              <img src="./shots/paper.png" alt="The paper Attention Is All You Need, opened as a PDF tab, with a sentence highlighted" />
              <span className="fw-markup" aria-hidden>
                <b>Highlight</b>
                <span>Underline</span>
                <span>Note</span>
                <span>Save</span>
                <span>Done</span>
              </span>
              <span className="fw-close">
                <X size={10} strokeWidth={3} />
              </span>
            </div>
            <div className="fw-half">
              <img src="./shots/page-transformer-reading.png" alt="The Wikipedia article on transformers in reading mode" />
              <span className="fw-close">
                <X size={10} strokeWidth={3} />
              </span>
            </div>
          </div>
        </div>
      </div>
      {!still && (
      <div className="shots-tabs" role="tablist" aria-label="Views of fis">
        {SCENES.map((s, n) => (
          <button
            key={s.key}
            role="tab"
            aria-selected={n === i}
            className="shots-tab"
            onClick={() => {
              setI(n)
              setHold(true)
            }}
          >
            {s.label}
            <span className="shots-progress" data-run={(!hold && n === i) || undefined} key={`${s.key}-${i}`} />
          </button>
        ))}
      </div>
      )}
    </div>
  )
}
