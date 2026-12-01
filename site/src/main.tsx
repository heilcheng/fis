import { StrictMode, useEffect, useRef, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import './kit/stageshow.css'
import './site.css'
import { Shots } from './Shots'
import { Article } from './demos/Article'
import { Book } from './demos/Book'
import { AgentHub } from './demos/AgentHub'
import { AgentRun } from './demos/AgentRun'
import { Paper } from './demos/Paper'
import bench from './bench.json'
import { useWidth } from './useWidth'
import { Race } from './Race'
import { Build } from './Build'
import { Decode } from './Decode'
import { Compare, Hardening, Light, Modes } from './Details'

const REPO = 'https://github.com/heilcheng/fis'


function Measured({ render, fallback = 1100 }: { render: (width: number) => ReactNode; fallback?: number }) {
  const [ref, width] = useWidth<HTMLDivElement>(fallback)
  return <div ref={ref}>{render(width)}</div>
}


function Nav() {
  const [scrolled, setScrolled] = useState(false)
  useEffect(() => {
    const on = () => setScrolled(window.scrollY > 24)
    on()
    window.addEventListener('scroll', on, { passive: true })
    return () => window.removeEventListener('scroll', on)
  }, [])
  return (
    <header className="nav" data-scrolled={scrolled || undefined}>
      <div className="wrap">
        <a className="brand" href="#top" aria-label="fis">
          fis
        </a>
        <nav className="nav-links" aria-label="Sections">
          <a href="#private">Privacy</a>
          <a href="#browser">Features</a>
          <a href="#numbers">Benchmarks</a>
          <a href="#agents">Agents</a>
          <a href={REPO}>GitHub</a>
        </nav>
        <a className="btn btn--small" href="#get">
          Get fis
        </a>
      </div>
    </header>
  )
}




function App() {
  const note = (bench as { note?: string }).note
  useEffect(() => {
    // The hero copy surfaces once the first frame is on screen.
    const show = () => document.documentElement.classList.remove('m-enter')
    const id = requestAnimationFrame(() => requestAnimationFrame(show))
    // A background tab may not run frames; the copy must never stay hidden.
    const late = window.setTimeout(show, 400)
    return () => {
      cancelAnimationFrame(id)
      clearTimeout(late)
    }
  }, [])
  return (
    <div className="page" id="top">
      <Nav />
      <main>
        <section className="hero" aria-label="fis">
          <div className="wrap">
            <div className="hero-copy">
              <h1 className="display enter">A browser that keeps to itself.</h1>
              <div className="enter">
                <p className="lead">
                  <b>fis is a native Mac browser written in Rust.</b> It blocks trackers, changes your fingerprint on every site and sends nothing home.
                </p>
                <div className="hero-actions">
                  <a className="btn" href="#get">
                    Get fis for Mac
                  </a>
                  <a className="btn btn--light" href="#film">
                    Watch the film
                  </a>
                </div>
              </div>
            </div>
            <Shots />
          </div>
        </section>

        <section className="section film" id="film">
          <div className="wrap">
            <video controls preload="none" playsInline poster="./film/poster.jpg" src="./film/fis-demo.mp4" aria-label="fis in 36 seconds" />
          </div>
        </section>

        <section className="section" id="private">
          <div className="wrap">
            <h2 className="title">Every site sees a different you.</h2>
            <p className="read-lede">
              One test page, read on two sites in fis. <b>What a tracker would use to recognise you changes from site to site</b>; what everyone reports stays the same.
            </p>
            <div className="priv-row">
              <Decode />
              <div className="priv-modes">
                <h3 className="sub-title">Three modes, one switch.</h3>
                <Modes />
              </div>
            </div>
            <h3 className="sub-title">Against the defaults of other browsers.</h3>
            <Compare />
            <h3 className="sub-title">Hardened underneath.</h3>
            <Hardening />
          </div>
        </section>

        <section className="section" id="numbers">
          <div className="wrap">
            <div className="head">
              <h2 className="title">Written in Rust. Measured, not claimed.</h2>
            </div>
            <Race />
            {note && <p className="bench-note" dangerouslySetInnerHTML={{ __html: note }} />}
            <h3 className="sub-title">Lighter by design, not just by language.</h3>
            <Light />
            <h3 className="sub-title">Built the way Mac apps are built.</h3>
            <Build />
          </div>
        </section>


        <section className="section" id="browser">
          <div className="wrap">
            <h2 className="title">Read it, mark it, keep it in Obsidian.</h2>
            <ReadDemos />
          </div>
        </section>

        <section className="section" id="agents">
          <div className="wrap">
            <h2 className="title">Hand a task to your agent. Watch it work.</h2>
            <p className="read-lede">
              Ask from fis, and your agent takes it: a personal bot like Grok Bot or Muse, Claude Code, Codex, or a local model, connected through MCP or fis&rsquo;s task runner. It browses in fis&rsquo;s own Agent profile while you watch, and reports back. The report lands in your Obsidian vault with everything else you keep. Your own tabs and logins stay out of reach.
            </p>
            <AgentHub />
            <div className="panel">
              <Measured render={(w) => <AgentRun width={w} />} />
            </div>
          </div>
        </section>

        <section className="section" id="get">
          <div className="wrap">
            <h2 className="title">Get it.</h2>
            <div className="get">
              <div className="get-card">
                <h3>Download</h3>
                <p>Free for macOS 26 on Apple silicon. Under 5 MB.</p>
                <a className="btn get-btn" href="https://github.com/heilcheng/fis/releases/latest/download/fis-0.1.0-arm64.zip">
                  Download fis 0.1.0
                </a>
                <p className="get-small">First open: macOS asks because fis is free and not notarized. Click Done, then System Settings, Privacy &amp; Security, Open Anyway. Once.</p>
              </div>
              <div className="get-card">
                <h3>Homebrew</h3>
                <p>Installs and opens without the warning. The download is checked against its SHA-256 first.</p>
                <pre>brew install --cask heilcheng/fis/fis</pre>
                <p className="get-small">
                  Or build it: <a href={REPO}>github.com/heilcheng/fis</a>, MIT licence.
                </p>
              </div>
            </div>
          </div>
        </section>

      </main>

      <footer className="footer">
        <div className="wrap">
          <div className="foot-grid">
            <p className="closing">
              That&rsquo;s the tour.
              <br />
              The rest is open water.
            </p>
            <div className="foot-col">
              <strong>Browser</strong>
              <a href="#private">Privacy</a>
              <a href="#browser">Features</a>
              <a href="#numbers">Benchmarks</a>
            </div>
            <div className="foot-col">
              <strong>Project</strong>
              <a href={REPO}>GitHub</a>
              <a href={`${REPO}/blob/main/docs/security.md`}>Security notes</a>
              <a href={`${REPO}/blob/main/docs/research/browser-benchmarks.md`}>How it was measured</a>
            </div>
          </div>
          <div className="wordmark" aria-hidden>
            fis
          </div>
          <div className="legal">
            <span>Made in Rust for the Mac</span>
            <a href="#top">Back to top</a>
          </div>
        </div>
      </footer>
    </div>
  )
}

// ?still=browse|split|read draws only the fis window, still, for the README pictures.
const still = new URLSearchParams(location.search).get('still') as 'browse' | 'split' | 'read' | null

// Two ways of reading: a paper as a PDF, and an article in reading mode.
function ReadDemos() {
  const [which, setWhich] = useState<'paper' | 'article' | 'book'>('paper')
  return (
    <>
      <p className="read-lede">
        Mark up a PDF with Apple&rsquo;s PDFKit, highlight an article in reading mode, or save a book from Goodreads. Each one lands in your Obsidian vault as a note that joins the rest.
      </p>
      <div className="read-tabs" role="tablist" aria-label="What you are reading">
        <button role="tab" aria-selected={which === 'paper'} onClick={() => setWhich('paper')}>
          A paper
        </button>
        <button role="tab" aria-selected={which === 'article'} onClick={() => setWhich('article')}>
          An article
        </button>
        <button role="tab" aria-selected={which === 'book'} onClick={() => setWhich('book')}>
          A book
        </button>
      </div>
      <div className="panel">
        {which === 'paper' ? (
          <Measured key="paper" render={(w) => <Paper width={w} />} />
        ) : which === 'article' ? (
          <Measured key="article" render={(w) => <Article width={w} />} />
        ) : (
          <Measured key="book" render={(w) => <Book width={w} />} />
        )}
      </div>
    </>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {new URLSearchParams(location.search).has('banner') ? (
      <div className="banner">
        <div className="banner-copy">
          <div className="banner-mark">fis</div>
          <p>The lightest, privacy-focused Mac browser.</p>
          <small>Least memory of 12 browsers measured · Blocks fingerprinting and trackers · Native, in Rust · Free and open source</small>
        </div>
        <div className="banner-shot">
          <Shots still="browse" />
        </div>
      </div>
    ) : new URLSearchParams(location.search).has('demo') ? (
      <div className="still">
        <ReadDemos />
      </div>
    ) : still ? (
      <div className="still">
        <Shots still={still} />
      </div>
    ) : (
      <App />
    )}
  </StrictMode>,
)
