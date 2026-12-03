export interface PreviewBrowserViewport { width: number; height: number }
export interface PreviewBrowserTab { id: string; title: string; url: string; selected: boolean }
export interface PreviewBrowserFrame {
  data: string;
  mimeType: 'image/jpeg';
  sequence: number;
  timestamp: number;
}
export interface PreviewBrowserView {
  pageId: string;
  viewRevision: number;
  url: string;
  viewport: PreviewBrowserViewport;
  tabs: PreviewBrowserTab[];
  frame?: PreviewBrowserFrame;
}
export interface PreviewBrowserTarget { pageId: string; viewRevision: number }
export type PreviewBrowserInput =
  | { kind: 'mouseMove'; x: number; y: number }
  | { kind: 'mouseDown' | 'mouseUp'; x: number; y: number; button: 'left' | 'middle' | 'right'; clickCount?: number }
  | { kind: 'wheel'; deltaX: number; deltaY: number }
  | { kind: 'keyDown' | 'keyUp'; key: string }
  | { kind: 'insertText'; text: string }
  | { kind: 'copy' | 'cut' }
  | { kind: 'paste'; text: string }
  | { kind: 'navigate'; url: string }
  | { kind: 'reload' }
  | { kind: 'releaseInput' }
  | { kind: 'selectTab'; id: string }
  | { kind: 'viewport'; width: number; height: number };
export interface PreviewBrowserInputResult { view: PreviewBrowserView; clipboardText?: string }
export type PreviewBrowserEvent =
  | { event: 'view'; view: PreviewBrowserView }
  | { event: 'unavailable'; error: string; diagnostics?: unknown };
