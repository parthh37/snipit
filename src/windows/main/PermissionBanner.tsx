import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  api,
  errorMessage,
  PERMISSION_NEEDED_EVENT,
  type Permission,
  type Permissions,
} from "../../lib/api";

/** How often to look whether a missing permission has been granted, ms. */
const POLL = 1500;

const TEXT: Record<Permission, { title: string; body: string }> = {
  screenRecording: {
    title: "Snipit needs permission to capture the screen.",
    body: "Switch on Snipit under Screen & System Audio Recording in System Settings, then restart Snipit. Until then macOS only shows it your wallpaper.",
  },
  accessibility: {
    title: "Scrolling captures need one more permission.",
    body: "Switch on Snipit under Accessibility in System Settings, so it can turn the mouse wheel in other apps.",
  },
};

/**
 * Explains the macOS permission that is missing. Screen recording is always asked for;
 * accessibility only once a scrolling capture has been tried.
 */
export default function PermissionBanner({
  notify,
}: {
  notify: (message: string) => void;
}) {
  const [permissions, setPermissions] = useState<Permissions>();
  const [asked, setAsked] = useState<Permission>();

  const check = useCallback(() => {
    api
      .getPermissions()
      .then(setPermissions)
      .catch(() => {});
  }, []);

  useEffect(() => {
    check();
    window.addEventListener("focus", check);
    const off = listen<Permission>(PERMISSION_NEEDED_EVENT, (e) => {
      setAsked(e.payload);
      check();
    });
    return () => {
      window.removeEventListener("focus", check);
      void off.then((f) => f());
    };
  }, [check]);

  const missing: Permission | undefined = !permissions
    ? undefined
    : !permissions.screenRecording
      ? "screenRecording"
      : asked === "accessibility" && !permissions.accessibility
        ? "accessibility"
        : undefined;

  // It is granted in another app, which doesn't tell this one.
  useEffect(() => {
    if (!missing) return;
    const id = window.setInterval(check, POLL);
    return () => window.clearInterval(id);
  }, [missing, check]);

  if (!missing) return null;
  const { title, body } = TEXT[missing];
  const button = "rounded-md px-3 py-1.5 font-medium whitespace-nowrap";

  return (
    <div
      role="alert"
      className="flex flex-wrap items-center gap-3 border-b border-amber-300 bg-amber-50 px-6 py-3 text-sm text-amber-900 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
    >
      <p className="min-w-64 flex-1">
        <span className="block font-medium">{title}</span>
        {body}
      </p>
      <button
        type="button"
        onClick={() =>
          api
            .openPermissionSettings(missing)
            .catch((e) => notify(errorMessage(e)))
        }
        className={`${button} bg-amber-900 text-white hover:bg-amber-800 dark:bg-amber-300 dark:text-amber-950 dark:hover:bg-amber-200`}
      >
        Open System Settings
      </button>
      {missing === "screenRecording" && (
        <button
          type="button"
          onClick={() => void api.restartApp()}
          className={`${button} border border-amber-900/30 hover:bg-amber-900/10 dark:border-amber-200/30 dark:hover:bg-amber-200/10`}
        >
          Restart Snipit
        </button>
      )}
    </div>
  );
}
