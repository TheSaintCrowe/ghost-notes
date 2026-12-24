import { useEffect, useMemo, useRef, useState } from "react";
import { FolderSearch, Search } from "lucide-react";
import { listApps, pickExe } from "../api";
import type { AppChoice, AppInfo } from "../types";
import { AppIcon } from "./AppIcon";

export function AppPicker({
  startWith,
  onPick,
  onError,
}: {
  startWith?: AppInfo | null;
  onPick: (app: AppInfo | null) => void;
  onError: (message: string) => void;
}) {
  const [apps, setApps] = useState<AppChoice[] | null>(null);
  const [picked, setPicked] = useState<AppInfo | null>(startWith ?? null);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(!startWith);
  const [at, setAt] = useState(0);
  const listRef = useRef<HTMLUListElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    listApps()
      .then(setApps)
      .catch((e) => onError(String(e)));
  }, [onError]);

  const shown = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = (apps ?? []).filter((a) => words.every((w) => a.name.toLowerCase().includes(w)));
    if (words.length === 0) return hits;
    const rank = (a: AppChoice) => (a.name.toLowerCase().startsWith(words[0]) ? 0 : 1);
    return [...hits].sort((a, b) => rank(a) - rank(b));
  }, [apps, query]);

  useEffect(() => setAt(0), [query]);
  useEffect(() => {
    listRef.current?.children[at]?.scrollIntoView({ block: "nearest" });
  }, [at]);

  const pick = (app: AppInfo) => {
    setPicked(app);
    setOpen(false);
    setQuery("");
    onPick({ id: app.id, name: app.name, exe: app.exe, lastSeen: app.lastSeen });
  };

  if (!open && picked) {
    return (
      <button
        type="button"
        data-testid="picked-app"
        onClick={() => {
          setOpen(true);
          requestAnimationFrame(() => inputRef.current?.focus());
        }}
        className="w-full h-10 px-3 rounded-lg bg-[#17171B] hover:bg-[#1E1E24] border border-[#2A2A32] flex items-center gap-2.5 text-left transition-colors"
      >
        <AppIcon app={picked} />
        <span className="flex-1 truncate text-[13px] font-medium">{picked.name}</span>
        <span className="text-[12px] text-[#8E939E]">Change</span>
      </button>
    );
  }

  return (
    <div>
      <div className="h-10 px-3 rounded-lg bg-[#17171B] border border-[#3A3B46] flex items-center gap-2.5">
        <Search className="w-4 h-4 text-[#8E939E] shrink-0" />
        <input
          ref={inputRef}
          autoFocus
          data-testid="app-search"
          aria-label="Search for an app"
          placeholder="Which app? It doesn't have to be open"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") setAt((i) => Math.min(shown.length - 1, i + 1));
            else if (e.key === "ArrowUp") setAt((i) => Math.max(0, i - 1));
            else if (e.key === "Enter" && shown[at]) pick(shown[at]);
            else if (e.key === "Escape" && picked) {
              e.stopPropagation();
              setOpen(false);
            } else return;
            e.preventDefault();
          }}
          className="flex-1 min-w-0 bg-transparent outline-none text-[13px] placeholder:text-[#747986]"
        />
        <button
          type="button"
          data-testid="btn-browse-exe"
          title="Choose a program file"
          aria-label="Choose a program file"
          onClick={() =>
            void pickExe()
              .then((app) => app && pick(app))
              .catch((e) => onError(String(e)))
          }
          className="p-1 -mr-1 rounded text-[#8E939E] hover:text-[#F2F3F5]"
        >
          <FolderSearch className="w-4 h-4" />
        </button>
      </div>
      <ul ref={listRef} data-testid="app-list" className="mt-1.5 h-[168px] overflow-y-auto">
        {shown.map((app, i) => (
          <li key={app.id}>
            <button
              type="button"
              data-testid="app-choice"
              onMouseMove={() => setAt(i)}
              onClick={() => pick(app)}
              className={`w-full h-[34px] px-3 rounded-md flex items-center gap-2.5 text-left ${
                i === at ? "bg-[#22222A]" : ""
              }`}
            >
              <AppIcon app={app} size={18} />
              <span className="flex-1 truncate text-[13px]">{app.name}</span>
              {app.running && <span className="text-[11.5px] text-[#6EE7B7]">open now</span>}
            </button>
          </li>
        ))}
        {apps === null && <li className="px-3 py-2 text-[12.5px] text-[#8E939E]">Looking for your apps…</li>}
        {apps !== null && shown.length === 0 && (
          <li className="px-3 py-2 text-[12.5px] text-[#8E939E]">
            Nothing called that. The folder button lets you choose the program file yourself.
          </li>
        )}
      </ul>
    </div>
  );
}
