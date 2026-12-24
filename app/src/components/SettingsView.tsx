import { useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { forgetApps, loadBackup, pauseHotkeys, quit, saveBackup, saveSettings } from "../api";
import type { AppState, Hotkeys, Settings } from "../types";
import { formatKeyEvent } from "../utils/hotkeys";
import { noteStyle } from "../utils/looks";
import { ColorDots } from "./ColorDots";

const KEYS: { id: keyof Hotkeys; label: string; hint: string }[] = [
  { id: "noteHere", label: "Note on this app", hint: "Drops an empty note on whatever is in front" },
  { id: "quickNote", label: "Note for any app", hint: "Small add box. The app doesn't have to be open" },
  { id: "toggleAll", label: "Hide or show notes", hint: "Everything at once" },
  { id: "toggleGhost", label: "Click through notes", hint: "Clicks reach the app behind them, and back again" },
];

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="mb-8">
      <h2 className="mb-2 text-[14px] font-semibold">{title}</h2>
      <div className="rounded-xl bg-[#121215] border border-[#27272A] divide-y divide-[#1F1F26]">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  return (
    <div className="px-4 py-3 flex items-center justify-between gap-6">
      <div className="min-w-0">
        <p className="text-[13px]">{label}</p>
        {hint && <p className="text-[12px] text-[#8E939E]">{hint}</p>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

function Switch({ on, label, id, onChange }: { on: boolean; label: string; id: string; onChange: (on: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      data-testid={`set-${id}`}
      onClick={() => onChange(!on)}
      className={`h-6 w-11 rounded-full border transition-colors ${
        on ? "bg-[#E2E8F0] border-[#E2E8F0]" : "bg-[#1C1C22] border-[#30303B]"
      }`}
    >
      <span
        className={`block h-4 w-4 rounded-full transition-transform ${
          on ? "translate-x-[23px] bg-[#0B0B0D]" : "translate-x-[3px] bg-[#8E939E]"
        }`}
      />
    </button>
  );
}

const plainButton =
  "h-8 px-3 rounded-lg bg-[#1B1B21] hover:bg-[#25252D] border border-[#2C2C35] text-[12.5px] transition-colors";

export function SettingsView({ all, showMessage }: { all: AppState; showMessage: (message: string) => void }) {
  const { settings } = all;
  const [recording, setRecording] = useState<keyof Hotkeys | null>(null);
  const [keyError, setKeyError] = useState<string | null>(null);

  const latest = useRef(settings);
  const saving = useRef(0);
  if (saving.current === 0) latest.current = settings;
  const save = async (patch: Partial<Settings>): Promise<string | null> => {
    const before = latest.current;
    const next = { ...before, ...patch };
    latest.current = next;
    saving.current++;
    try {
      await saveSettings(next);
      return null;
    } catch (e) {
      if (latest.current === next) latest.current = before;
      return String(e);
    } finally {
      saving.current--;
    }
  };
  const set = (patch: Partial<Settings>) => void save(patch).then((e) => e && showMessage(e));
  const setKey = (id: keyof Hotkeys, combo: string) =>
    void save({ hotkeys: { ...latest.current.hotkeys, [id]: combo } }).then(setKeyError);

  useEffect(() => {
    if (!recording) return;
    setKeyError(null);
    void pauseHotkeys(true);
    const stop = () => setRecording(null);
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") return stop();
      const combo = formatKeyEvent(e);
      if (!combo) return;
      stop();
      void pauseHotkeys(false).then(() => combo !== settings.hotkeys[recording] && setKey(recording, combo));
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", stop);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", stop);
      void pauseHotkeys(false);
    };
  }, [recording]);

  return (
    <main data-testid="settings" className="flex-1 min-w-0 overflow-y-auto px-8 py-7">
      <div className="max-w-[640px] mx-auto">
        <h1 className="mb-6 text-[20px] font-semibold tracking-[-0.01em]">Settings</h1>

        <Section title="Shortcuts">
          {KEYS.map(({ id, label, hint }) => (
            <Row
              key={id}
              label={label}
              hint={all.refusedHotkeys.includes(id) ? "Another program already uses this one. Pick a different one" : hint}
            >
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  data-testid={`key-${id}`}
                  onClick={() => setRecording(id)}
                  className={`min-w-[120px] h-8 px-3 rounded-lg border text-[12.5px] tabular-nums ${
                    recording === id
                      ? "bg-[#E2E8F0] border-[#E2E8F0] text-[#0B0B0D] font-medium"
                      : all.refusedHotkeys.includes(id)
                        ? "bg-[#2A1F14] border-[#6B4A1E] text-[#FCD34D]"
                        : "bg-[#0B0B0D] border-[#2C2C35] hover:border-[#4A4A57]"
                  }`}
                >
                  {recording === id ? "Press the keys" : settings.hotkeys[id] || "Off"}
                </button>
                <button
                  type="button"
                  title="Switch it off"
                  aria-label={`Switch off: ${label}`}
                  data-testid={`key-off-${id}`}
                  onClick={() => setKey(id, "")}
                  className={`w-6 h-8 flex items-center justify-center text-[#8E939E] hover:text-[#F2F3F5] ${
                    settings.hotkeys[id] ? "" : "invisible"
                  }`}
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            </Row>
          ))}
          {keyError && (
            <p role="alert" data-testid="key-error" className="px-4 py-2.5 text-[12.5px] text-[#FCA5A5]">
              {keyError}
            </p>
          )}
        </Section>

        <Section title="Notes">
          <Row label="Look" hint="For all notes">
            <div className="flex gap-2">
              {(["dark", "paper"] as const).map((look) => (
                <button
                  key={look}
                  type="button"
                  aria-pressed={settings.look === look}
                  data-testid={`look-${look}`}
                  onClick={() => set({ look })}
                  style={noteStyle(settings.defaultColor, look)}
                  className={`w-[84px] h-11 rounded-lg border text-[12.5px] ${
                    settings.look === look ? "outline outline-2 outline-offset-2 outline-[#E2E8F0]" : ""
                  }`}
                >
                  {look === "dark" ? "Dark" : "Paper"}
                </button>
              ))}
            </div>
          </Row>
          <Row label="Color" hint="For new notes">
            <ColorDots value={settings.defaultColor} onPick={(defaultColor) => set({ defaultColor })} />
          </Row>
          <Row label="Text size" hint="For new notes">
            <div className="flex items-center gap-3">
              <input
                type="range"
                min={10}
                max={28}
                step={1}
                aria-label="Text size"
                data-testid="set-font"
                value={settings.defaultFontSize}
                onChange={(e) => set({ defaultFontSize: Number(e.target.value) })}
                className="w-36 accent-[#E2E8F0]"
              />
              <span className="w-10 text-right text-[12.5px] text-[#B4B8C2] tabular-nums">{settings.defaultFontSize} px</span>
            </div>
          </Row>
          <Row label="See-through" hint="For new notes">
            <div className="flex items-center gap-3">
              <input
                type="range"
                min={0}
                max={80}
                step={5}
                aria-label="See-through"
                data-testid="set-opacity"
                value={100 - settings.defaultOpacity}
                onChange={(e) => set({ defaultOpacity: 100 - Number(e.target.value) })}
                className="w-36 accent-[#E2E8F0]"
              />
              <span className="w-10 text-right text-[12.5px] text-[#B4B8C2] tabular-nums">{100 - settings.defaultOpacity}%</span>
            </div>
          </Row>
        </Section>

        <Section title="Behavior">
          <Row label="Fade in and out">
            <Switch id="fade" label="Fade in and out" on={settings.fade} onChange={(fade) => set({ fade })} />
          </Row>
          <Row label="Hide notes from screenshots and streams" hint="You still see them, your viewers don't">
            <Switch
              id="capture"
              label="Hide notes from screenshots and streams"
              on={settings.hideFromCapture}
              onChange={(hideFromCapture) => set({ hideFromCapture })}
            />
          </Row>
          <Row label="Start with Windows" hint="Needed if notes should pop up right after a restart">
            <Switch
              id="autostart"
              label="Start with Windows"
              on={settings.startWithWindows}
              onChange={(startWithWindows) => set({ startWithWindows })}
            />
          </Row>
          <Row label="Start in the background" hint="No window, only the ghost next to the clock">
            <Switch
              id="hidden"
              label="Start in the background"
              on={settings.startHidden}
              onChange={(startHidden) => set({ startHidden })}
            />
          </Row>
        </Section>

        <Section title="Your data">
          <Row label="Remember apps I use" hint="Only their names, on this PC, so you can pick them later">
            <div className="flex items-center gap-3">
              <button
                type="button"
                data-testid="forget-apps"
                className={plainButton}
                onClick={() => void forgetApps().then(() => showMessage("Forgot every app without a note"), (e) => showMessage(String(e)))}
              >
                Forget them
              </button>
              <Switch
                id="remember"
                label="Remember apps I use"
                on={settings.rememberApps}
                onChange={(rememberApps) => set({ rememberApps })}
              />
            </div>
          </Row>
          <Row label="Backup" hint="All notes in one file. Loading one adds to what you have">
            <div className="flex gap-2">
              <button
                type="button"
                className={plainButton}
                onClick={() => void saveBackup().then((ok) => ok && showMessage("Backup saved"), (e) => showMessage(String(e)))}
              >
                Save
              </button>
              <button
                type="button"
                className={plainButton}
                onClick={() =>
                  void loadBackup().then(
                    (n) => n !== null && showMessage(n === 0 ? "You already have all of those" : `Added ${n} ${n === 1 ? "note" : "notes"}`),
                    (e) => showMessage(String(e))
                  )
                }
              >
                Load
              </button>
            </div>
          </Row>
          <Row label="Quit Ghost Notes" hint="No notes pop up until you start it again">
            <button
              type="button"
              data-testid="btn-quit"
              onClick={() => void quit()}
              className="h-8 px-3 rounded-lg bg-[#2A1417] hover:bg-[#3B1E22] border border-[#4A2328] text-[12.5px] text-[#FCA5A5]"
            >
              Quit
            </button>
          </Row>
        </Section>
        <p className="pb-4 text-[12px] text-[#747986]">Ghost Notes {all.version}</p>
      </div>
    </main>
  );
}
