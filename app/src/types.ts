export type NoteColor = "ghost" | "yellow" | "green" | "blue" | "purple" | "pink" | "red";

export interface Line {
  text: string;
  done: boolean;
}

export interface Note {
  id: string;
  appId: string;
  lines: Line[];
  checklist: boolean;
  color: NoteColor;
  opacity: number;
  ghost: boolean;
  fontSize: number;
  once: boolean;
  done: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface AppInfo {
  id: string;
  name: string;
  exe: string;
  lastSeen: string;
}

export interface AppChoice extends AppInfo {
  running: boolean;
  used: boolean;
}

export interface Hotkeys {
  noteHere: string;
  quickNote: string;
  toggleAll: string;
  toggleGhost: string;
}

export interface Settings {
  hotkeys: Hotkeys;
  startWithWindows: boolean;
  startHidden: boolean;
  fade: boolean;
  hideFromCapture: boolean;
  rememberApps: boolean;
  look: "dark" | "paper";
  defaultColor: NoteColor;
  defaultFontSize: number;
  defaultOpacity: number;
}

export interface AppState {
  data: { notes: Note[]; apps: Record<string, AppInfo> };
  settings: Settings;
  refusedHotkeys: string[];
  allHidden: boolean;
  version: string;
}

export type NotePatch = Partial<
  Pick<Note, "lines" | "checklist" | "color" | "opacity" | "ghost" | "fontSize" | "once" | "done" | "appId">
>;
