import { BookOpen, FileText, Folder, PanelLeft, Search } from 'lucide-react'
import type { ReactNode, Ref } from 'react'

// fis as the demos draw it: the sidebar with its address field and tabs grouped by
// profile, the notice line fis writes at the bottom of the sidebar, and the page in
// a card. On a phone the sidebar is hidden, as Toggle Sidebar does in the app.

export type FisTab = { title: string; icon?: string; file?: boolean; on?: boolean }

export function FisFrame({
  address,
  tabs,
  notice,
  reader,
  compact,
  card,
  children,
  group = 'Personal',
  above,
}: {
  address: string
  tabs: FisTab[]
  notice?: string
  reader?: boolean | 'hidden'
  compact: boolean
  card?: Ref<HTMLDivElement>
  children: ReactNode
  /** The profile the tabs belong to. */
  group?: string
  /** Other profiles, shown folded above it. */
  above?: string[]
}) {
  return (
    <div className="fp-fis" data-compact={compact || undefined}>
      {!compact && (
        <aside className="fp-side">
          <div className="fp-bar">
            <span className="fp-lights">
              <i /> <i /> <i />
            </span>
            <PanelLeft size={15} strokeWidth={1.6} />
          </div>
          <div className="fp-address">
            <Search size={12} strokeWidth={2} />
            <span>{address}</span>
            {reader !== 'hidden' && (
              <span className="fp-book" data-target="book" data-cursor="pointer" data-on={reader || undefined}>
                <BookOpen size={13} strokeWidth={2} />
              </span>
            )}
          </div>
          {above?.map((name) => (
            <div key={name} className="fp-group fp-group--folded">
              <div className="fp-head">
                <Folder size={13} strokeWidth={1.8} /> {name}
              </div>
            </div>
          ))}
          <div className="fp-group">
            <div className="fp-head">
              <Folder size={13} strokeWidth={1.8} /> {group}
            </div>
            {tabs.map((t) => (
              <div key={t.title} className="fp-tab" data-on={t.on || undefined}>
                {t.file ? <FileText size={13} strokeWidth={1.8} className="fp-pdf" /> : <img src={`./icons/${t.icon}.png`} alt="" />}
                <span>{t.title}</span>
              </div>
            ))}
          </div>
          <div className="fp-notice" data-show={notice || undefined}>
            {notice}
          </div>
        </aside>
      )}
      <div className="fp-card" ref={card}>
        {children}
      </div>
    </div>
  )
}
