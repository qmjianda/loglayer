import { useCallback, useEffect, useRef, useState } from 'react';
import { getBackendUrl } from '../utils';
import { apiFetch } from '../utils/auth';
import { initBridge } from '../bridge_client';

export interface FileWatchStatus {
  fileId: string;
  sessionId: string;
  revision: number;
  sequence: number;
  generation: number;
  appendedTotal: number;
  state: 'ready' | 'updating' | 'unavailable';
  change: string;
  rawLineCount: number;
  lineCount: number;
  matchCount: number;
  size: number;
}

export function useFileWatch(
  openIds: readonly string[],
  onCommit: (status: FileWatchStatus) => void,
) {
  const [watched, setWatched] = useState<Record<string, true>>({});
  const [statuses, setStatuses] = useState<Record<string, FileWatchStatus>>({});
  const jobs = useRef(new Map<string, AbortController>());
  const committed = useRef(new Map<string, FileWatchStatus>());
  const latest = useRef(new Map<string, FileWatchStatus>());
  const onCommitRef = useRef(onCommit);
  onCommitRef.current = onCommit;

  const accept = useCallback((data: FileWatchStatus, polled: boolean) => {
    const id = data.fileId;
    const previous = latest.current.get(id);
    if (previous && previous.sessionId !== data.sessionId && !polled) return;
    if (
      previous?.sessionId === data.sessionId &&
      (previous.sequence > data.sequence ||
        (previous.sequence === data.sequence && data.state === 'updating'))
    )
      return;
    latest.current.set(id, data);
    const applied = committed.current.get(id);
    if (
      data.state === 'ready' &&
      (applied?.sessionId !== data.sessionId || applied.revision < data.revision)
    ) {
      committed.current.set(id, data);
      onCommitRef.current(data);
    }
    setStatuses((prev) => ({ ...prev, [id]: data }));
  }, []);

  const stopWatching = useCallback((id: string) => {
    jobs.current.get(id)?.abort();
    jobs.current.delete(id);
    setWatched((prev) => {
      const next = { ...prev };
      delete next[id];
      return next;
    });
  }, []);

  const startWatching = useCallback(
    (id: string) => {
      if (jobs.current.has(id)) return;
      const controller = new AbortController();
      let timer: number | undefined;
      controller.signal.addEventListener('abort', () => window.clearTimeout(timer), { once: true });
      jobs.current.set(id, controller);
      setWatched((prev) => ({ ...prev, [id]: true }));
      const poll = async () => {
        try {
          const response = await apiFetch(`${getBackendUrl()}/api/check_file_watch`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ file_id: id }),
            signal: controller.signal,
          });
          const data = (await response.json()) as FileWatchStatus;
          if (controller.signal.aborted) return;
          if (!response.ok || data.fileId !== id) throw new Error('Watch unavailable');
          accept(data, true);
        } catch {
          if (!controller.signal.aborted) {
            setStatuses((prev) => ({
              ...prev,
              [id]: { ...prev[id], fileId: id, state: 'unavailable' },
            }));
          }
        } finally {
          if (!controller.signal.aborted) {
            timer = window.setTimeout(() => void poll(), 1200);
          }
        }
      };
      void poll();
    },
    [accept],
  );

  useEffect(() => {
    for (const id of jobs.current.keys()) {
      if (!openIds.includes(id)) stopWatching(id);
    }
    for (const id of committed.current.keys()) {
      if (!openIds.includes(id)) committed.current.delete(id);
    }
    for (const id of latest.current.keys()) {
      if (!openIds.includes(id)) {
        latest.current.delete(id);
        setStatuses((prev) => {
          const next = { ...prev };
          delete next[id];
          return next;
        });
      }
    }
  }, [openIds, stopWatching]);

  useEffect(() => {
    let disposed = false;
    let signal: import('../types').FileBridgeAPI['fileWatchUpdated'];
    const onUpdate = (data: FileWatchStatus) => {
      if (latest.current.get(data.fileId)?.sessionId === data.sessionId) accept(data, false);
    };
    void initBridge().then((api) => {
      if (disposed || !api) return;
      signal = api.fileWatchUpdated;
      signal?.connect(onUpdate);
    });
    return () => {
      disposed = true;
      signal?.disconnect(onUpdate);
    };
  }, [accept]);

  useEffect(() => {
    const current = jobs.current;
    return () => {
      current.forEach((controller) => controller.abort());
      current.clear();
    };
  }, []);

  return { watched, statuses, startWatching, stopWatching };
}
