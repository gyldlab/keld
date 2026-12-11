// Test-only observation of the stock app's completed Ready/echo and awaited
// Quit Reply. No inherited descriptor, lifecycle input, or permission grant.

const READY = "ready\n";
const QUIT_REPLY = "quit-replied\n";

/** Start once after the canonical Ready/echo observer has completed. */
export function observeReadyPeer(path: string): () => void {
  let active: Bun.Socket<undefined> | undefined;
  let finished = false;

  function retire(socket: Bun.Socket<undefined>): void {
    if (active === socket) active = undefined;
    try {
      socket.terminate();
    } catch {
      // The observer is nonauthoritative. Missing evidence fails the test,
      // never the application or its actual shutdown.
    }
  }

  try {
    void Bun.connect<undefined>({
      unix: path,
      socket: {
        open(socket) {
          try {
            if (finished) {
              retire(socket);
              return;
            }
            socket.unref();
            socket.timeout(90);
            if (socket.write(READY) !== READY.length) {
              retire(socket);
              return;
            }
            active = socket;
          } catch {
            retire(socket);
          }
        },
        // No data from the observer can affect the app's lifecycle.
        data(socket) {
          retire(socket);
        },
        error(socket) {
          retire(socket);
        },
        timeout(socket) {
          retire(socket);
        },
        end(socket) {
          retire(socket);
        },
        close(socket) {
          if (active === socket) active = undefined;
        },
      },
    }).catch(() => {});
  } catch {
    // An unavailable observer must not change normal application behavior.
  }

  // Called only after the real session.quit() promise resolves. Do not await
  // a diagnostic acknowledgment, retry a partial send, or delay process.exit.
  return () => {
    finished = true;
    const socket = active;
    active = undefined;
    if (!socket) return;
    try {
      if (socket.write(QUIT_REPLY) !== QUIT_REPLY.length) {
        retire(socket);
      } else {
        socket.end();
      }
    } catch {
      retire(socket);
    }
  };
}
