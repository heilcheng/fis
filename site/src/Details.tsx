import { Check, Minus, X } from 'lucide-react'
import { useState } from 'react'

// The privacy modes, what fis does against other browsers' defaults, the
// hardening behind it, and the work that keeps memory and CPU down. Every
// line here matches the code or a measurement in the repository.

const MODES = [
  {
    name: 'Relaxed',
    note: 'For a site that breaks. Fewest changes to pages.',
    on: ['HTTPS upgrade for known sites', 'Third-party cookies blocked by WebKit'],
    off: ['Tracker and ad blocking', 'Link cleaning', 'Global Privacy Control', 'Fingerprint randomisation'],
  },
  {
    name: 'Balanced',
    note: 'The default. Private without breaking the web.',
    on: [
      'Trackers and ads blocked, about 136,000 rules',
      'Canvas, WebGL, audio and plugin readings changed per site and per launch',
      'Processor count reported as 8',
      'Tracking parameters removed from links',
      'Global Privacy Control on every request',
      'Lockdown Mode in private tabs',
    ],
    off: [],
  },
  {
    name: 'Private',
    note: 'Everything in Balanced, and you look like everyone else.',
    on: [
      'Everything in Balanced',
      'Time zone reported as UTC',
      'A standard screen size, 1440 by 900',
      'US English in headers and on pages',
      'One microphone and one camera until a site is allowed',
    ],
    off: [],
  },
]

export function Modes() {
  const [i, setI] = useState(1)
  const m = MODES[i]
  return (
    <div className="modes">
      <div className="modes-tabs" role="tablist" aria-label="Privacy modes">
        {MODES.map((x, n) => (
          <button key={x.name} role="tab" aria-selected={n === i} className="modes-tab" onClick={() => setI(n)}>
            {x.name}
          </button>
        ))}
      </div>
      <p className="modes-note">{m.note}</p>
      <ul className="modes-list" key={m.name}>
        {m.on.map((t) => (
          <li key={t}>
            <Check size={16} strokeWidth={2.4} className="ok" /> {t}
          </li>
        ))}
        {m.off.map((t) => (
          <li key={t} className="is-off">
            <Minus size={16} strokeWidth={2.4} /> {t}
          </li>
        ))}
      </ul>
    </div>
  )
}

type Cell = 'yes' | 'part' | 'no' | string
const LOGO: Record<string, string> = {
  fis: './icon.png', Safari: './logos/safari.png', Chrome: './logos/chrome.png', Edge: './logos/edge.png', Brave: './logos/brave.png',
  Firefox: './logos/firefox.png', Mullvad: './logos/mullvad.png', LibreWolf: './logos/librewolf.svg', DuckDuckGo: './logos/duckduckgo.png',
}
const COLS = ['fis', 'Safari', 'Chrome', 'Edge', 'Brave', 'Firefox', 'Mullvad', 'LibreWolf', 'DuckDuckGo']
const ROWS: { label: string; cells: Cell[] }[] = [
  { label: 'Third-party cookies blocked', cells: ['yes', 'yes', 'no', 'part', 'yes', 'yes', 'unk', 'yes', 'yes'] },
  { label: 'Trackers blocked', cells: ['yes', 'part', 'no', 'yes', 'yes', 'part', 'yes', 'yes', 'yes'] },
  { label: 'Ads blocked', cells: ['yes', 'no', 'no', 'no', 'yes', 'no', 'yes', 'yes', 'part'] },
  { label: 'Fingerprint randomised per site', cells: ['yes', 'part', 'no', 'part', 'yes', 'part', 'uniform', 'uniform', 'part'] },
  { label: 'Global Privacy Control', cells: ['yes', 'no', 'no', 'no', 'yes', 'part', 'unk', 'yes', 'yes'] },
  { label: 'Tracking parameters removed', cells: ['yes', 'part', 'no', 'no', 'yes', 'part', 'yes', 'yes', 'yes'] },
  { label: 'No telemetry to the vendor', cells: ['yes', 'part', 'no', 'no', 'part', 'no', 'yes', 'yes', 'part'] },
]

function Mark({ v }: { v: Cell }) {
  if (v === 'yes') return <Check size={18} strokeWidth={2.6} className="ok" aria-label="Yes" />
  if (v === 'part') return <Minus size={18} strokeWidth={2.6} className="part" aria-label="Partly" />
  if (v === 'uniform') return <span className="uniform" title="Every user is made to look the same instead">Same</span>
  if (v === 'unk') return <span className="unk" title="Not confirmed by a source">?</span>
  return <X size={16} strokeWidth={2.4} className="no" aria-label="No" />
}

export function Compare() {
  return (
    <div className="compare">
      <table>
        <thead>
          <tr>
            <th />
            {COLS.map((c) => (
              <th key={c} data-fis={c === 'fis' || undefined}>
                <img className="compare-logo" src={LOGO[c]} alt="" />
                {c}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {ROWS.map((r) => (
            <tr key={r.label}>
              <th scope="row">{r.label}</th>
              {r.cells.map((v, n) => (
                <td key={n} data-fis={n === 0 || undefined}>
                  <Mark v={v} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      <p className="compare-note">
        Defaults out of the box, in normal windows. A dash means only in some modes or only partly, such as Firefox in Strict mode or Safari in Private Browsing. Mullvad Browser and LibreWolf defend against fingerprinting the other way: they make every user report the same values, marked Same. A question mark is a default I could not confirm from a source. Tor Browser is left out until I can source its current defaults.{' '}
        <a href="https://github.com/heilcheng/fis/blob/main/docs/research/privacy-defaults.md">Sources for every cell</a>.
      </p>
    </div>
  )
}

const HARDENING = [
  ['App Sandbox and hardened runtime', 'fis can reach only the network and the files you choose.'],
  ['Lockdown Mode in private tabs', 'Apple’s strictest web settings, for pages you do not trust.'],
  ['Permissions per site and profile', 'Camera, microphone and downloads ask first, and private tabs never remember an answer.'],
  ['Extensions in the open', 'Every permission is listed before you add one; they never run in private tabs.'],
  ['Checked against CISA’s browser guidance', 'Item by item, with what is done and what is not.'],
  ['Security review on record', 'Each round of fixes and every open item is published in the repository.'],
]

export function Hardening() {
  return (
    <ul className="facts-grid">
      {HARDENING.map(([t, d]) => (
        <li key={t}>
          <b>{t}</b>
          <span>{d}</span>
        </li>
      ))}
    </ul>
  )
}

const LIGHT = [
  ['Two background tabs stay awake', 'The rest sleep ten seconds after you leave them and come back where you were: scroll, history, what you typed. Tabs you can hear, or on a call, never sleep.'],
  ['Sleep means gone', 'A sleeping tab\u2019s page is closed and WebKit\u2019s cache of spare processes emptied, so the memory really returns to the Mac.'],
  ['Video waits for a click', 'News and video sites start muted video on every page. fis lets it start when you press play, which is most of their memory and CPU.'],
  ['Hidden pages throttled', 'A tab you cannot see is taken out of the window and its timers slowed, so it stops waking the processor.'],
  ['Less to load', 'Ads and trackers are blocked before they download: pages that never run cost nothing.'],
  ['Native interface', 'Every control is AppKit, with no web view for the browser itself. The app is under 5 MB.'],
]

export function Light() {
  return (
    <ul className="facts-grid facts-grid--light">
      {LIGHT.map(([t, d]) => (
        <li key={t}>
          <b>{t}</b>
          <span>{d}</span>
        </li>
      ))}
    </ul>
  )
}
