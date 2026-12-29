// Host script for every frame, in a content world that page code cannot reach.
(() => {
  // The engine counts these bytes at once and the system gives no memory for them,
  // because nothing touches them. That needs a resizable buffer.
  if (!("resizable" in ArrayBuffer.prototype)) return;
  const SIZE = 4 * 1024 ** 2;
  const LIMIT = 4 * 1024 ** 3;
  let collecting = false;

  // Allocates until the engine did one full collection. Only a full collection
  // frees an object that outlived an earlier one.
  const collect = () => {
    if (collecting) return;
    collecting = true;
    // The engine reports a freed object only between two tasks. Messages, because a
    // hidden page gets few timers.
    const turn = new MessageChannel();
    let bytes = 0;
    let held = [];
    let holding = true;
    let old = {};
    const stop = () => {
      collecting = false;
      held = [];
      turn.port1.close();
    };
    const freed = new FinalizationRegistry((kind) => {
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
      if (!collecting) return;
      if (bytes >= LIMIT) return stop();
      try {
        for (let i = 0; i < 4; i++) {
          const buffer = new ArrayBuffer(SIZE, { maxByteLength: SIZE + 65536 });
          bytes += SIZE;
          if (holding) held.push(buffer);
        }
      } catch {
        return stop();
      }
      turn.port2.postMessage(0);
    };
    turn.port1.onmessage = fill;
    fill();
  };

  addEventListener("blur", () => {
    try {
      // Focus went to another frame of the same page.
      if (top.document.hasFocus()) return;
    } catch {
      // A frame of another origin cannot know that.
      return;
    }
    collect();
  });
})();
