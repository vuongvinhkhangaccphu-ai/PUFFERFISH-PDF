import { useEffect, useState } from "react";

export type PufferFishModalType =
  | "palette"
  | "recipes"
  | "vnPresets"
  | "splitView"
  | "history"
  | null;

export interface ActivityEntry {
  id: string;
  timestamp: number;
  action: string;
  fileName: string;
  inputBytes: number;
  outputBytes: number;
}

export interface FileNote {
  content: string;
  updatedAt: number;
}

const PINNED_TOOLS_KEY = "pufferfish_pinned_tools_v1";
const HISTORY_KEY = "pufferfish_activity_history_v1";
const NOTES_KEY = "pufferfish_file_notes_v1";

const STORE_EVENT = "pufferfish:store-updated";
const MODAL_EVENT = "pufferfish:open-modal";

export const DEFAULT_PINNED_TOOLS: string[] = [
  "pdfTextEditor",
  "merge",
  "split",
  "compress",
  "convert",
  "ocr",
  "watermark",
  "addPageNumbers",
  "sign",
  "addPassword",
  "rotate",
  "extractPages",
];

function safeReadJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return fallback;
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}

function safeWriteJson<T>(key: string, value: T): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
    window.dispatchEvent(new CustomEvent(STORE_EVENT));
  } catch {
    // Ignore quota or storage restriction errors
  }
}

export function getPinnedTools(): string[] {
  const stored = safeReadJson<string[] | null>(PINNED_TOOLS_KEY, null);
  return Array.isArray(stored) ? stored : DEFAULT_PINNED_TOOLS;
}

export function togglePinnedTool(toolId: string): string[] {
  const current = getPinnedTools();
  const next = current.includes(toolId)
    ? current.filter((id) => id !== toolId)
    : [toolId, ...current];
  safeWriteJson(PINNED_TOOLS_KEY, next);
  return next;
}

export function getActivityHistory(): ActivityEntry[] {
  const stored = safeReadJson<ActivityEntry[]>(HISTORY_KEY, []);
  return Array.isArray(stored) ? stored : [];
}

export function recordActivity(entry: Omit<ActivityEntry, "id" | "timestamp">): void {
  const current = getActivityHistory();
  const next: ActivityEntry[] = [
    {
      ...entry,
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
      timestamp: Date.now(),
    },
    ...current,
  ].slice(0, 100);
  safeWriteJson(HISTORY_KEY, next);
}

export function clearActivityHistory(): void {
  safeWriteJson(HISTORY_KEY, []);
}

export function getAllFileNotes(): Record<string, FileNote> {
  return safeReadJson<Record<string, FileNote>>(NOTES_KEY, {});
}

export function saveFileNote(fileKey: string, content: string): void {
  const all = getAllFileNotes();
  const trimmed = content.trim();
  if (!trimmed) {
    delete all[fileKey];
  } else {
    all[fileKey] = { content, updatedAt: Date.now() };
  }
  safeWriteJson(NOTES_KEY, all);
}

export function openPufferFishModal(modal: PufferFishModalType): void {
  window.dispatchEvent(new CustomEvent(MODAL_EVENT, { detail: modal }));
}

export function usePufferFishModalListener(
  onOpen: (modal: PufferFishModalType) => void,
): void {
  useEffect(() => {
    const handler = (event: Event) => {
      const custom = event as CustomEvent<PufferFishModalType>;
      onOpen(custom.detail ?? null);
    };
    window.addEventListener(MODAL_EVENT, handler);
    return () => window.removeEventListener(MODAL_EVENT, handler);
  }, [onOpen]);
}

export function usePufferFishData() {
  const [pinnedTools, setPinnedTools] = useState<string[]>(getPinnedTools);
  const [history, setHistory] = useState<ActivityEntry[]>(getActivityHistory);
  const [notes, setNotes] = useState<Record<string, FileNote>>(getAllFileNotes);

  useEffect(() => {
    const refresh = () => {
      setPinnedTools(getPinnedTools());
      setHistory(getActivityHistory());
      setNotes(getAllFileNotes());
    };
    window.addEventListener(STORE_EVENT, refresh);
    return () => window.removeEventListener(STORE_EVENT, refresh);
  }, []);

  const totalSavedBytes = history.reduce((sum, item) => {
    const diff = item.inputBytes - item.outputBytes;
    return diff > 0 ? sum + diff : sum;
  }, 0);

  return {
    pinnedTools,
    history,
    notes,
    totalSavedBytes,
    notesCount: Object.keys(notes).length,
  };
}

/** Strips Vietnamese diacritics for forgiving search matching ("gop" -> "gộp"). */
export function normalizeVietnamese(input: string): string {
  return input
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/g, "d")
    .replace(/[^a-z0-9\s]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return `${value >= 10 || idx === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[idx]}`;
}
