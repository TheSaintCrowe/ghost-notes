import { useCallback, useMemo, useRef, useState } from "react";
import { Check, Eye, EyeOff, Ghost, Minus, Plus, Search, Settings2, Square, X } from "lucide-react";
import { changeNote, deleteNote, thisWindow, toggleAll, useAppState, useNative } from "../api";
import type { AppState, Note, NotePatch } from "../types";
import { isEmpty, textOf } from "../utils/looks";
import { AppIcon } from "./AppIcon";
import { Composer } from "./Composer";
import { Dialog } from "./Dialog";
import { MoveTo } from "./MoveTo";
import { NoteCard } from "./NoteCard";
import { SettingsView } from "./SettingsView";

type View = "all" | "done" | "settings" | `app:${string}`;

function emptyMessage(view: View, all: AppState, searching: boolean): [string, string] {
  if (searching) return ["No note has that in it", "Try another word, or fewer letters."];
  if (view === "done") return ["Nothing done yet", "Notes you tick off wait here, in case you want them back."];
  const { noteHere } = all.settings.hotkeys;
  return [
    view === "all" ? "Haunt your first app" : "No notes on this app",
    noteHere
      ? `Press ${noteHere} while you're in it, or write one here for the next time you open it.`
      : "Write one here and it shows up the next time you open the app.",
  ];
}

export function MainWindow({ go }: { go: string }) {
  const [all] = useAppState();
  const [view, setView] = useState<View>(go === "settings" ? "settings" : "all");
  const [query, setQuery] = useState("");
  const [adding, setAdding] = useState(false);
  const [deleting, setDeleting] = useState<Note | null>(null);
  const [moving, setMoving] = useState<Note | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const messageTimer = useRef(0);

  const showMessage = useCallback((text: string) => {
    setMessage(text);
    window.clearTimeout(messageTimer.current);
    messageTimer.current = window.setTimeout(() => setMessage(null), 3500);
  }, []);
  useNative<string>("go", useCallback((to: string) => to === "settings" && setView("settings"), []));

  const { counts, shown } = useMemo(() => {
    const notes = all?.data.notes ?? [];
    const counts = new Map<string, number>();
    for (const n of notes) if (!n.done) counts.set(n.appId, (counts.get(n.appId) ?? 0) + 1);
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const shown = notes.filter((n) => {
      if (n.done !== (view === "done")) return false;
      if (view.startsWith("app:") && n.appId !== view.slice(4)) return false;
      const text = `${textOf(n.lines)} ${all?.data.apps[n.appId]?.name ?? ""}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
    return { counts, shown };
  }, [all, view, query]);

  if (!all) return <div className="h-screen bg-[#0B0B0D]" />;
  const { apps, notes } = all.data;
  const withNotes = [...counts.keys()]
    .map((id) => apps[id])
    .filter(Boolean)
    .sort((a, b) => a.name.localeCompare(b.name));
  const total = [...counts.values()].reduce((a, b) => a + b, 0);
  const viewedApp = view.startsWith("app:") ? apps[view.slice(4)] : undefined;
  const doneCount = notes.filter((n) => n.done).length;

  const change = (id: string, patch: NotePatch) => void changeNote(id, patch).catch((e) => showMessage(String(e)));
  const remove = (note: Note) => {
    setDeleting(null);
    void deleteNote(note.id).catch((e) => showMessage(String(e)));
  };

  const item = (id: View, label: string, count: number | null, icon: React.ReactNode) => (
    <button
      key={id}
      type="button"
      data-testid={`nav-${id}`}
      aria-current={view === id}
      onClick={() => setView(id)}
      className={`w-full h-9 px-3 rounded-lg flex items-center gap-2.5 text-left text-[13px] transition-colors ${
        view === id ? "bg-[#22222A] text-white" : "text-[#B4B8C2] hover:bg-[#17171C]"
      }`}
    >
      {icon}
      <span className="flex-1 truncate">{label}</span>
      {count !== null && <span className="text-[12px] text-[#8E939E] tabular-nums">{count}</span>}
    </button>
  );
  const windowButton = "h-9 w-10 flex items-center justify-center text-[#8E939E] hover:text-white hover:bg-[#1E1E25]";
  const [emptyTitle, emptyText] = emptyMessage(view, all, !!query.trim());

  return (
    <div className="h-screen flex flex-col bg-[#0B0B0D]">
      <header className="shrink-0 h-9 flex items-center border-b border-[#1A1A20]">
        <div data-tauri-drag-region className="flex-1 h-full pl-4 flex items-center gap-2 text-[12.5px] font-medium">
          <Ghost className="w-4 h-4 pointer-events-none" />
          <span className="pointer-events-none">Ghost Notes</span>
        </div>
        <button type="button" aria-label="Minimize" className={windowButton} onClick={() => void thisWindow().minimize()}>
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button type="button" aria-label="Maximize" className={windowButton} onClick={() => void thisWindow().toggleMaximize()}>
          <Square className="w-3 h-3" />
        </button>
        <button
          type="button"
          aria-label="Close. Notes keep working"
          title="Close. Notes keep working"
          className={`${windowButton} hover:!bg-[#DC2626]`}
          onClick={() => void thisWindow().close()}
        >
          <X className="w-4 h-4" />
        </button>
      </header>

      <div className="flex-1 min-h-0 flex">
        <nav className="shrink-0 w-[216px] p-3 flex flex-col border-r border-[#1A1A20]">
          <button
            type="button"
            data-testid="btn-new"
            onClick={() => setAdding(true)}
            className="mb-3 h-9 rounded-lg bg-[#E2E8F0] hover:bg-white text-[#0B0B0D] text-[13px] font-semibold flex items-center justify-center gap-1.5 transition-colors"
          >
            <Plus className="w-4 h-4" /> New note
          </button>
          {item("all", "All notes", total, <Ghost className="w-[18px] h-[18px]" />)}
          <div className="flex-1 min-h-0 overflow-y-auto py-2">
            {withNotes.map((a) => item(`app:${a.id}`, a.name, counts.get(a.id) ?? 0, <AppIcon app={a} size={18} />))}
          </div>
          {item("done", "Done", doneCount, <Check className="w-[18px] h-[18px]" />)}
          <button
            type="button"
            data-testid="btn-toggle-all"
            onClick={() => void toggleAll()}
            className={`w-full h-9 px-3 rounded-lg flex items-center gap-2.5 text-[13px] ${
              all.allHidden ? "text-[#FCD34D]" : "text-[#B4B8C2]"
            } hover:bg-[#17171C]`}
          >
            {all.allHidden ? <EyeOff className="w-[18px] h-[18px]" /> : <Eye className="w-[18px] h-[18px]" />}
            {all.allHidden ? "Notes are hidden" : "Hide all notes"}
          </button>
          {item("settings", "Settings", null, <Settings2 className="w-[18px] h-[18px]" />)}
        </nav>

        {view === "settings" ? (
          <SettingsView all={all} showMessage={showMessage} />
        ) : (
          <main className="flex-1 min-w-0 flex flex-col">
            <div className="shrink-0 px-6 pt-5 pb-4 flex items-center gap-4">
              <h1 className="flex-1 truncate text-[20px] font-semibold tracking-[-0.01em]">
                {view === "all" ? "All notes" : view === "done" ? "Done" : (viewedApp?.name ?? "Notes")}
              </h1>
              <label className="w-[220px] h-9 px-3 rounded-lg bg-[#131317] border border-[#26262E] focus-within:border-[#4A4A57] flex items-center gap-2">
                <Search className="w-4 h-4 text-[#8E939E] shrink-0" />
                <input
                  data-testid="search"
                  aria-label="Search notes"
                  placeholder="Search notes"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  className="flex-1 min-w-0 bg-transparent outline-none text-[13px] placeholder:text-[#747986]"
                />
              </label>
            </div>
            {shown.length > 0 ? (
              <div className="flex-1 min-h-0 overflow-y-auto px-6 pb-6">
                <div className="grid gap-3.5 grid-cols-[repeat(auto-fill,minmax(230px,1fr))]">
                  {shown.map((n) => (
                    <NoteCard
                      key={n.id}
                      note={n}
                      app={apps[n.appId]}
                      look={all.settings.look}
                      onChange={(patch) => change(n.id, patch)}
                      onDelete={() => (isEmpty(n) ? remove(n) : setDeleting(n))}
                      onMove={() => setMoving(n)}
                    />
                  ))}
                </div>
              </div>
            ) : (
              <div data-testid="empty" className="flex-1 flex flex-col items-center justify-center text-center px-8 pb-16">
                <Ghost className="w-12 h-12 mb-4 text-[#4A4B57]" strokeWidth={1.4} />
                <p className="text-[15px] font-semibold">{emptyTitle}</p>
                <p className="mt-1 max-w-[340px] text-[13px] leading-relaxed text-[#9CA1AC]">{emptyText}</p>
              </div>
            )}
          </main>
        )}
      </div>

      {adding && (
        <Dialog label="New note" onClose={() => setAdding(false)}>
          <div className="w-[440px] h-[400px]">
            <Composer
              settings={all.settings}
              startWith={viewedApp}
              onCancel={() => setAdding(false)}
              onDone={(app) => {
                setAdding(false);
                setQuery("");
                if (view === "done" || view === "settings") setView("all");
                showMessage(`Shows up when you open ${app.name}`);
              }}
            />
          </div>
        </Dialog>
      )}
      {moving && (
        <Dialog label="Move the note" onClose={() => setMoving(null)}>
          <div className="w-[400px]">
            <p className="mb-3 text-[14px] font-semibold">Move the note to</p>
            <MoveTo note={moving} showMessage={showMessage} onClose={() => setMoving(null)} />
          </div>
        </Dialog>
      )}
      {deleting && (
        <Dialog label="Delete the note" onClose={() => setDeleting(null)}>
          <div className="w-[320px]">
            <p className="text-[14px] font-semibold">Delete this note for good?</p>
            <p className="mt-1 text-[13px] text-[#9CA1AC]">"Done" keeps it out of the way too, and you can bring it back.</p>
            <div className="mt-4 flex justify-end gap-2">
              <button type="button" autoFocus onClick={() => setDeleting(null)} className="h-8 px-3 rounded-lg text-[12.5px] hover:bg-[#22222A]">
                Keep it
              </button>
              <button
                type="button"
                data-testid="confirm-delete"
                onClick={() => remove(deleting)}
                className="h-8 px-3.5 rounded-lg bg-[#3B1E22] hover:bg-[#54262C] text-[12.5px] font-semibold text-[#FCA5A5]"
              >
                Delete
              </button>
            </div>
          </div>
        </Dialog>
      )}
      {message && (
        <p
          role="status"
          data-testid="message"
          className="fixed bottom-5 left-1/2 -translate-x-1/2 z-50 px-4 py-2 rounded-lg bg-[#26262E] border border-[#3A3B46] text-[13px]"
        >
          {message}
        </p>
      )}
    </div>
  );
}
