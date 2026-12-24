import { useCallback, useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import logo from "../../../assets/icon.svg";
import Editor, { type EditorDoc } from "../../editor/Editor";
import type { Effects } from "../../editor/effects";
import { processCapture } from "../../editor/render";
import { decodeSnip } from "../../editor/snipFile";
import Presets from "../../presets/Presets";
import Gallery from "../../gallery/Gallery";
import {
  api,
  errorMessage,
  NAVIGATE_EVENT,
  SETTINGS_VIEW_EVENT,
  SETTINGS_CHANGED_EVENT,
  type Settings as AppSettings,
  type SettingsView,
  type ShortcutAction,
} from "../../lib/api";
import {
  CAPTURE_SAVED_EVENT,
  EDITOR_OPEN_EVENT,
  ERROR_EVENT,
  PROCESS_EVENT,
  type CaptureSaved,
  type OpenEditor,
  type ProcessCapture,
  annotateClipboard,
  repeatLastCapture,
  startCapture,
} from "../../lib/capture";
import { isMac, keys, modHeld, TRAY_NAME } from "../../lib/platform";
import Settings, { Keys } from "../../settings/Settings";
import PermissionBanner from "./PermissionBanner";
import UpdateBanner from "./UpdateBanner";
import { useUpdater } from "./useUpdater";

type View = "capture" | "gallery" | "settings";

const NAV: { view: View; label: string }[] = [
  { view: "capture", label: "Capture" },
  { view: "gallery", label: "Gallery" },
  { view: "settings", label: "Settings" },
];

const captureModes: {
  name: string;
  hint: string;
  shortcut: ShortcutAction;
  run: () => Promise<void>;
}[] = [
  {
    name: "Region or window",
    hint: "Drag to select an area, or click a window",
    shortcut: "captureRegion",
    run: () => startCapture("interactive"),
  },
  {
    name: "Full screen",
    hint: "Capture the monitor under the cursor",
    shortcut: "captureFullscreen",
    run: () => startCapture("fullscreen"),
  },
  {
    name: "Scrolling",
    hint: "A whole webpage or long window, scrolled and stitched",
    shortcut: "captureScrolling",
    run: () => startCapture("scrolling"),
  },
  {
    name: "From clipboard",
    hint: `Annotate a copied image (${keys("Ctrl+V")})`,
    shortcut: "annotateClipboard",
    run: annotateClipboard,
  },
];

export default function MainWindow() {
  const [version, setVersion] = useState<string>();
  const updater = useUpdater();
  const [view, setView] = useState<View>("capture");
  const [doc, setDoc] = useState<EditorDoc | null>(null);
  const [settings, setSettings] = useState<SettingsView>();
  const [galleryKey, setGalleryKey] = useState(0);
  const [toast, setToast] = useState<string>();
  const toastTimer = useRef<number>(undefined);

  const notify = useCallback((message: string) => {
    setToast(message);
    window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(undefined), 3000);
  }, []);

  const refreshGallery = useCallback(() => setGalleryKey((n) => n + 1), []);

  const openSnip = useCallback(
    async (path: string, effects?: Effects) => {
      try {
        const [png, projectBytes] = await Promise.all([
          api.readSnip(path),
          api.readSnipProject(path),
        ]);
        let project = null;
        if (projectBytes.byteLength) {
          try {
            project = await decodeSnip(new Uint8Array(projectBytes));
          } catch (e) {
            // The flattened PNG still opens; only the annotations' editability is lost.
            notify(`Couldn't reopen the annotations: ${errorMessage(e)}`);
          }
        }
        setDoc({ path, png, project, effects });
      } catch (e) {
        notify(errorMessage(e));
      }
    },
    [notify],
  );

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => setVersion(undefined));
    api
      .getSettings()
      .then(setSettings)
      .catch((e) => notify(errorMessage(e)));
  }, [notify]);

  useEffect(() => {
    const subscriptions = [
      listen<OpenEditor>(
        EDITOR_OPEN_EVENT,
        (e) => void openSnip(e.payload.path, e.payload.effects),
      ),
      listen<ProcessCapture>(PROCESS_EVENT, (e) => {
        const { path, effects, copy } = e.payload;
        processCapture(path, effects, copy)
          .then(() => {
            refreshGallery();
            notify(
              copy
                ? "Copied with effects and saved to the gallery"
                : "Saved to the gallery with effects",
            );
          })
          .catch((err) => notify(errorMessage(err)));
      }),
      listen<CaptureSaved>(CAPTURE_SAVED_EVENT, (e) => {
        refreshGallery();
        if (e.payload.copied) {
          notify("Copied to clipboard and saved to the gallery");
        }
      }),
      listen<string>(ERROR_EVENT, (e) => notify(e.payload)),
      listen<SettingsView>(SETTINGS_VIEW_EVENT, (e) => setSettings(e.payload)),
      listen<string>(NAVIGATE_EVENT, (e) => {
        if (NAV.some((item) => item.view === e.payload)) {
          setView(e.payload as View);
        }
      }),
      listen<AppSettings>(SETTINGS_CHANGED_EVENT, (e) =>
        setSettings((view) => view && { ...view, settings: e.payload }),
      ),
    ];
    return () => {
      for (const sub of subscriptions) void sub.then((off) => off());
    };
  }, [notify, openSnip, refreshGallery]);

  // Files can also come and go outside Snipit, so look again whenever the window comes back.
  useEffect(() => {
    const onVisible = () => {
      if (document.visibilityState === "visible") refreshGallery();
    };
    window.addEventListener("focus", refreshGallery);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      window.removeEventListener("focus", refreshGallery);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [refreshGallery]);

  // Ctrl+V (⌘V on a Mac) outside the editor annotates the clipboard image.
  useEffect(() => {
    if (doc) return;
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      if (target.tagName === "INPUT" || target.tagName === "TEXTAREA") return;
      if (modHeld(e) && e.key.toLowerCase() === "v") {
        e.preventDefault();
        annotateClipboard().catch((err) => notify(errorMessage(err)));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [doc, notify]);

  const regionKey = settings?.settings.shortcuts.captureRegion;
  const reservedByWindows =
    !!settings?.printscreenReservedByWindows &&
    !!regionKey?.includes("PrintScreen");
  const regionKeyFailed = !!settings?.shortcutErrors.captureRegion;

  return (
    <main className="flex h-full flex-col">
      <UpdateBanner
        state={updater.status}
        onInstall={updater.install}
        onDismiss={updater.dismiss}
      />
      {isMac && <PermissionBanner notify={notify} />}
      {doc ? (
        <Editor
          doc={doc}
          onClose={() => setDoc(null)}
          onSaved={refreshGallery}
          notify={notify}
          onOpenSnip={(path) => void openSnip(path)}
          refreshKey={galleryKey}
        />
      ) : (
        <>
          <header className="flex items-center gap-3 border-b border-zinc-200 px-6 py-3 dark:border-zinc-800">
            <img src={logo} alt="" className="size-8" />
            <h1 className="mr-4 text-lg leading-tight font-semibold">Snipit</h1>
            <nav className="flex gap-1">
              {NAV.map((item) => (
                <button
                  key={item.view}
                  type="button"
                  onClick={() => setView(item.view)}
                  className={`rounded-lg px-3 py-1.5 text-sm ${
                    view === item.view
                      ? "bg-zinc-200/70 font-medium dark:bg-zinc-800"
                      : "text-zinc-600 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:bg-zinc-900"
                  }`}
                >
                  {item.label}
                </button>
              ))}
            </nav>
          </header>

          <section className="flex-1 overflow-auto px-6 py-6">
            {view === "capture" && (
              <>
                {(reservedByWindows || regionKeyFailed) && (
                  <div className="mb-6 flex flex-wrap items-center gap-3 rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200">
                    <p className="flex-1">
                      {reservedByWindows
                        ? "Windows is using the Print Screen key for Snipping Tool. Turn off “Use the Print screen key to open screen capture” to capture with PrtSc."
                        : `Snipit couldn't register its capture shortcut; another app is probably using it. Pick a different key in Settings, or capture from here or the ${TRAY_NAME} menu.`}
                    </p>
                    <button
                      type="button"
                      onClick={() =>
                        reservedByWindows
                          ? void api.openKeyboardSettings()
                          : setView("settings")
                      }
                      className="rounded-md bg-amber-900 px-3 py-1.5 font-medium text-white hover:bg-amber-800 dark:bg-amber-300 dark:text-amber-950 dark:hover:bg-amber-200"
                    >
                      {reservedByWindows
                        ? "Open keyboard settings"
                        : "Change shortcut"}
                    </button>
                  </div>
                )}

                <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
                  <h2 className="text-sm font-medium text-zinc-500 uppercase dark:text-zinc-400">
                    New capture
                    {!!settings?.settings.captureDelay && (
                      <span className="ml-2 font-normal normal-case">
                        · waits {settings.settings.captureDelay} s first
                      </span>
                    )}
                  </h2>
                  {settings?.settings.lastCapture && (
                    <button
                      type="button"
                      onClick={() =>
                        repeatLastCapture().catch((e) =>
                          notify(errorMessage(e)),
                        )
                      }
                      title="Capture the same area again"
                      className="flex items-center gap-2 text-sm text-brand-600 hover:underline dark:text-brand-500"
                    >
                      Repeat last capture
                      {settings.settings.shortcuts.repeatLastCapture && (
                        <span className="text-zinc-500 no-underline">
                          <Keys
                            accelerator={
                              settings.settings.shortcuts.repeatLastCapture
                            }
                          />
                        </span>
                      )}
                    </button>
                  )}
                </div>
                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
                  {captureModes.map((mode) => {
                    const accel = settings?.settings.shortcuts[mode.shortcut];
                    return (
                      <button
                        key={mode.name}
                        type="button"
                        onClick={() =>
                          mode.run().catch((e) => notify(errorMessage(e)))
                        }
                        className="rounded-xl border border-zinc-200 bg-white p-5 text-left shadow-sm transition hover:border-brand-500 hover:shadow-md focus-visible:outline-2 focus-visible:outline-brand-500 dark:border-zinc-800 dark:bg-zinc-900"
                      >
                        <span className="block font-medium">{mode.name}</span>
                        <span className="mt-1 block text-sm text-zinc-500 dark:text-zinc-400">
                          {mode.hint}
                        </span>
                        {accel && (
                          <span className="mt-3 block text-zinc-500">
                            <Keys accelerator={accel} />
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>

                {settings && (
                  <Presets
                    view={settings}
                    onChange={setSettings}
                    notify={notify}
                  />
                )}

                <div className="mt-8 mb-4 flex items-center justify-between">
                  <h2 className="text-sm font-medium text-zinc-500 uppercase dark:text-zinc-400">
                    Recent snips
                  </h2>
                  <button
                    type="button"
                    onClick={() => setView("gallery")}
                    className="text-sm text-brand-600 hover:underline dark:text-brand-500"
                  >
                    View gallery
                  </button>
                </div>
                <Gallery
                  refreshKey={galleryKey}
                  onOpen={(snip) => void openSnip(snip.path)}
                  notify={notify}
                  limit={4}
                />
              </>
            )}

            {view === "gallery" && (
              <Gallery
                refreshKey={galleryKey}
                onOpen={(snip) => void openSnip(snip.path)}
                notify={notify}
                folder={settings?.galleryDir}
              />
            )}

            {view === "settings" && (
              <Settings
                view={settings}
                onChange={setSettings}
                notify={notify}
              />
            )}
          </section>

          <footer className="flex items-center justify-between border-t border-zinc-200 px-6 py-3 text-xs text-zinc-400 dark:border-zinc-800 dark:text-zinc-500">
            <span>
              Closing this window keeps Snipit running in the {TRAY_NAME}.
            </span>
            <span className="flex items-center gap-3">
              <button
                type="button"
                onClick={updater.checkForUpdates}
                disabled={updater.checking}
                className="hover:text-zinc-600 disabled:opacity-60 dark:hover:text-zinc-300"
              >
                {updater.checking
                  ? "Checking for updates…"
                  : "Check for updates"}
              </button>
              <span>{version ? `v${version}` : ""}</span>
            </span>
          </footer>
        </>
      )}

      {toast && (
        <div
          role="status"
          className="pointer-events-none fixed inset-x-0 bottom-14 flex justify-center"
        >
          <div className="rounded-lg bg-zinc-900/90 px-4 py-2 text-sm text-white shadow-lg dark:bg-zinc-100/95 dark:text-zinc-900">
            {toast}
          </div>
        </div>
      )}
    </main>
  );
}
