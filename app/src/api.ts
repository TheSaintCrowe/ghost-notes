import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";
import type { AppChoice, AppInfo, AppState, Line, Note, NoteColor, NotePatch, Settings } from "./types";

export const getAppState = () => invoke<AppState>("get_state");
export const changeNote = (id: string, patch: NotePatch) => invoke<Note>("change_note", { id, patch });
export const deleteNote = (id: string) => invoke<void>("delete_note", { id });
export const putNoteAway = (id: string) => invoke<void>("put_note_away", { id });
export const listApps = () => invoke<AppChoice[]>("list_apps");
export const pickExe = () => invoke<AppInfo | null>("pick_exe");
export const saveSettings = (next: Settings) => invoke<Settings>("save_settings", { next });
export const pauseHotkeys = (paused: boolean) => invoke<void>("pause_hotkeys", { paused });
export const addApp = (known: AppInfo) => invoke<void>("add_app", { known });
export const forgetApps = () => invoke<void>("forget_apps");
export const saveBackup = () => invoke<boolean>("save_backup");
export const loadBackup = () => invoke<number | null>("load_backup");
export const toggleAll = () => invoke<void>("toggle_all");
export const closeQuick = () => invoke<void>("close_quick");
export const quit = () => invoke<void>("quit");
export const addNote = (note: {
  app: AppInfo;
  lines: Line[];
  checklist: boolean;
  color: NoteColor;
  once: boolean;
}) => invoke<Note>("add_note", { note });

export function useNative<T>(event: string, handler: (payload: T) => void) {
  useEffect(() => {
    let gone = false;
    let stop = () => {};
    void listen<T>(event, (e) => handler(e.payload)).then((un) => (gone ? un() : (stop = un)));
    return () => {
      gone = true;
      stop();
    };
  }, [event, handler]);
}

export function useAppState(): [AppState | null, string] {
  const [state, setState] = useState<[AppState | null, string]>([null, ""]);
  const load = useCallback((from: string) => {
    void getAppState().then((all) => setState([all, from]));
  }, []);
  useEffect(() => load(""), [load]);
  useNative("changed", load);
  return state;
}

export function useNoteText(id: string, onError: (message: string | null) => void) {
  const pending = useRef<Line[] | null>(null);
  const timer = useRef(0);
  const flush = useCallback(() => {
    window.clearTimeout(timer.current);
    const lines = pending.current;
    if (!lines) return;
    changeNote(id, { lines })
      .then(() => {
        if (pending.current === lines) pending.current = null;
        onError(null);
      })
      .catch((e) => {
        onError(String(e));
        if (pending.current === lines) timer.current = window.setTimeout(flush, 2000);
      });
  }, [id, onError]);
  const write = useCallback(
    (lines: Line[], now: boolean) => {
      pending.current = lines;
      window.clearTimeout(timer.current);
      if (now) flush();
      else timer.current = window.setTimeout(flush, 300);
    },
    [flush]
  );
  useEffect(() => {
    window.addEventListener("blur", flush);
    window.addEventListener("pagehide", flush);
    return () => {
      window.removeEventListener("blur", flush);
      window.removeEventListener("pagehide", flush);
      flush();
    };
  }, [flush]);
  return { pending, write, flush };
}

export const thisWindow = () => getCurrentWindow();

const icons = new Map<string, Promise<string | null>>();
export function appIcon(exe: string): Promise<string | null> {
  let icon = icons.get(exe);
  if (!icon) {
    icon = invoke<string | null>("app_icon", { exe }).catch(() => null);
    icons.set(exe, icon);
  }
  return icon;
}
