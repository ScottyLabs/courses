import { scheduleContent, type Schedule } from "./schedules.ts";

type Callbacks = {
  save: (value: Schedule, signal: AbortSignal) => Promise<Schedule>;
  saved: (value: Schedule) => void;
  failed: (issue: unknown) => void;
  saving: (active: boolean) => void;
};

/** One revisioned write at a time; edits made during a write remain queued. */
export class ScheduleAutosaver {
  private pending: Schedule | null = null;
  private latest: Schedule | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private running: Promise<boolean> | null = null;
  private controller = new AbortController();
  constructor(
    private callbacks: Callbacks,
    private delay = 450,
  ) {}

  queue(value: Schedule) {
    this.pending = structuredClone(value);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      void this.start();
    }, this.delay);
  }
  flush(): Promise<boolean> {
    clearTimeout(this.timer);
    return this.start();
  }
  reset() {
    clearTimeout(this.timer);
    this.controller.abort();
    this.controller = new AbortController();
    this.pending = null;
    this.latest = null;
    this.running = null;
    this.callbacks.saving(false);
  }
  private start(): Promise<boolean> {
    if (this.running) return this.running;
    if (!this.pending) return Promise.resolve(true);
    const controller = this.controller;
    this.callbacks.saving(true);
    this.running = this.drain(controller.signal).finally(() => {
      if (controller !== this.controller) return;
      this.running = null;
      this.callbacks.saving(false);
    });
    return this.running;
  }
  private async drain(signal: AbortSignal): Promise<boolean> {
    while (this.pending && !signal.aborted) {
      const value = this.pending;
      this.pending = null;
      if (this.latest?.id === value.id) {
        if (scheduleContent(this.latest) === scheduleContent(value)) continue;
        value.revision = this.latest.revision;
      }
      try {
        // eslint-disable-next-line no-await-in-loop -- Each write requires the revision returned by the preceding write.
        const saved = await this.callbacks.save(value, signal);
        if (signal.aborted) return false;
        this.latest = saved;
        this.callbacks.saved(saved);
      } catch (issue) {
        if (!signal.aborted) {
          this.pending ??= value;
          clearTimeout(this.timer);
          this.callbacks.failed(issue);
        }
        return false;
      }
    }
    return !signal.aborted;
  }
}
