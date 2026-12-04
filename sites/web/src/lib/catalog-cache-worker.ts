/* eslint-disable unicorn/require-post-message-target-origin -- A dedicated worker posts only to its parent. */
/// <reference lib="webworker" />

type CacheWrite = { root: FileSystemDirectoryHandle; name: string; blob: Blob };

async function writeFile({ root, name, blob }: CacheWrite) {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  const file = await root.getFileHandle(name, { create: true });
  const handle = await file.createSyncAccessHandle();
  try {
    handle.truncate(0);
    let position = 0;
    while (position < bytes.length) {
      const written = handle.write(bytes.subarray(position), { at: position });
      if (written <= 0) throw new Error("Catalog cache write failed.");
      position += written;
    }
    handle.flush();
  } finally {
    handle.close();
  }
}

self.addEventListener("message", (event: MessageEvent<CacheWrite>) => {
  void writeFile(event.data).then(
    () => {
      self.postMessage({ ok: true });
    },
    () => {
      self.postMessage({ ok: false });
    },
  );
});
