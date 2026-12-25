import { useCallback, useRef, useState } from "react";

interface State<T> {
  past: T[];
  present: T;
  future: T[];
}

const LIMIT = 200;
/** Changes of the same kind closer together than this (ms) are one undo step. */
const MERGE_WITHIN = 900;

/** Undo/redo over immutable snapshots. */
export function useHistory<T>(initial: T) {
  const [state, setState] = useState<State<T>>({
    past: [],
    present: initial,
    future: [],
  });

  /** The last merged change, so the next one of its kind can join it. */
  const merging = useRef<{ key: string; at: number } | null>(null);

  /** Records an undo step. `base` is what undo returns to (defaults to the present). */
  const commit = useCallback((next: T, base?: T) => {
    merging.current = null;
    setState((s) => ({
      past: [...s.past, base ?? s.present].slice(-LIMIT),
      present: next,
      future: [],
    }));
  }, []);

  /**
   * Like `commit`, but a run of changes with the same `key` (dragging a slider, holding an
   * arrow key) makes a single undo step.
   */
  const commitMerged = useCallback((next: T, key: string) => {
    const now = performance.now();
    const last = merging.current;
    const joins = last?.key === key && now - last.at < MERGE_WITHIN;
    merging.current = { key, at: now };
    setState((s) => ({
      past: joins ? s.past : [...s.past, s.present].slice(-LIMIT),
      present: next,
      future: [],
    }));
  }, []);

  /**
   * Records an undo step computed from the latest present. Async edits (pixel tools) use
   * this, so changes made while they ran aren't overwritten.
   */
  const commitWith = useCallback((fn: (present: T) => T) => {
    merging.current = null;
    setState((s) => ({
      past: [...s.past, s.present].slice(-LIMIT),
      present: fn(s.present),
      future: [],
    }));
  }, []);

  /** Changes the present without an undo step (e.g. while typing). */
  const replace = useCallback((next: T) => {
    setState((s) => ({ ...s, present: next }));
  }, []);

  const undo = useCallback(() => {
    merging.current = null;
    setState((s) =>
      s.past.length
        ? {
            past: s.past.slice(0, -1),
            present: s.past[s.past.length - 1],
            future: [s.present, ...s.future],
          }
        : s,
    );
  }, []);

  const redo = useCallback(() => {
    merging.current = null;
    setState((s) =>
      s.future.length
        ? {
            past: [...s.past, s.present],
            present: s.future[0],
            future: s.future.slice(1),
          }
        : s,
    );
  }, []);

  const reset = useCallback((next: T) => {
    merging.current = null;
    setState({ past: [], present: next, future: [] });
  }, []);

  return {
    present: state.present,
    canUndo: state.past.length > 0,
    canRedo: state.future.length > 0,
    commit,
    commitMerged,
    commitWith,
    replace,
    undo,
    redo,
    reset,
  };
}
