// Host script for every frame, in a content world that page code cannot reach.
(() => {
  // The engine counts these bytes at once and the system gives no memory for them,
  // because nothing touches them. That needs a resizable buffer.
  if (!("resizable" in ArrayBuffer.prototype)) return;
  const SIZE = 4 * 1024 ** 2;
  const LIMIT = 4 * 1024 ** 3;
  // The attempt that runs. Each `blur` replaces it, because the page can cancel its timer.
  // The engine can report an object of an ended one later.
  let running;

  // Allocates until the engine did one full collection. Only a full collection
  // frees an object that outlived an earlier one.
  const collect = () => {
    const attempt = {};
    running = attempt;
    let bytes = 0;
    let last = performance.now();
    let held = [];
    let holding = true;
    let old = {};
    const stop = () => {
      running = undefined;
      held = [];
    };
    const freed = new FinalizationRegistry((kind) => {
      if (running !== attempt) return;
      if (kind === "old") return stop();
      // One collection is done. Buffers that live through it bring the engine to its
      // limit, and buffers that die give the limit its true size: take turns.
      old = undefined;
      held = [];
      holding = !holding;
      freed.register({}, "young");
    });
    freed.register(old, "old");
    freed.register({}, "young");
    const fill = () => {
      if (running !== attempt) return;
      try {
        // The focus only went to another frame of the page, or the user is back. The
        // garbage then waits for the next time. In a frame of another origin this throws.
        if (bytes >= LIMIT || top.document.hasFocus()) return stop();
        // 1 MB for each millisecond: the engine collects beside the page, and buffers that
        // come faster raise its next limit. The page could then keep far more garbage later.
        // WebKit can slow the timer to one in a second, so a step has up to 64 MB.
        const now = performance.now();
        for (
          let ms = Math.min(now - last, 64);
          ms >= 4 && bytes < LIMIT;
          ms -= 4
        ) {
          const buffer = new ArrayBuffer(SIZE, { maxByteLength: SIZE + 65536 });
          bytes += SIZE;
          if (holding) held.push(buffer);
        }
        last = now;
      } catch {
        return stop();
      }
      setTimeout(fill, 4);
    };
    fill();
  };

  addEventListener("blur", collect);
})();
