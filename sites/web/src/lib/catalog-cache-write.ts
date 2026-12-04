type CacheWrite = { root: FileSystemDirectoryHandle; name: string; blob: Blob };

function writeInWorker(data: CacheWrite, signal?: AbortSignal) {
  return new Promise<void>((resolve, reject) => {
    const worker = new Worker(new URL("./catalog-cache-worker.ts", import.meta.url), {
      type: "module",
    });
    const close = () => {
      worker.terminate();
      signal?.removeEventListener("abort", cancel);
    };
    const cancel = () => {
      close();
      reject(new DOMException("Catalog cache write canceled.", "AbortError"));
    };
    signal?.addEventListener("abort", cancel, { once: true });
    worker.addEventListener(
      "message",
      (event: MessageEvent<{ ok: boolean }>) => {
        close();
        if (event.data.ok) resolve();
        else reject(new Error("Catalog cache write failed."));
      },
      { once: true },
    );
    worker.addEventListener(
      "error",
      () => {
        close();
        reject(new Error("Catalog cache worker failed."));
      },
      { once: true },
    );
    if (signal?.aborted === true) cancel();
    else {
      try {
        // eslint-disable-next-line unicorn/require-post-message-target-origin -- A dedicated worker, not a window.
        worker.postMessage(data);
      } catch (error) {
        close();
        reject(error instanceof Error ? error : new Error("Catalog cache worker failed."));
      }
    }
  });
}

/** Sync OPFS writes in a worker also support Safari versions before createWritable. */
export async function writeCatalogCache(
  root: FileSystemDirectoryHandle,
  name: string,
  blob: Blob,
  signal?: AbortSignal,
) {
  signal?.throwIfAborted();
  try {
    await writeInWorker({ root, name, blob }, signal);
    signal?.throwIfAborted();
  } catch (error) {
    await root.removeEntry(name).catch(() => {});
    throw error;
  }
}
