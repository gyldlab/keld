// Isolated local platform fixture. Not Keld runtime or an authority decision.
use std::{cell::RefCell, fs::File, io::{Write, stdout}, path::PathBuf, sync::mpsc, thread};
use tao::{event::Event, event_loop::{ControlFlow, EventLoop}, platform::macos::WindowExtMacOS, window::{Window, WindowBuilder}};
use wry::{WebView, WebViewBuilder};

struct Owner { view: WebView, window: Window, send: mpsc::Sender<()>, worker: thread::JoinHandle<std::io::Result<()>> }
thread_local! { static OWNER: RefCell<Option<Owner>> = const { RefCell::new(None) }; }
unsafe extern "C" { fn fixture_install(window: *mut std::ffi::c_void, veto_first: bool) -> bool; fn fixture_ready(); }
fn emit(s: &str) { println!("{s}"); stdout().flush().expect("flush"); }

#[unsafe(no_mangle)]
extern "C" fn fixture_release() -> bool {
    OWNER.with(|slot| {
        let Some(Owner { view, window, send, worker }) = slot.borrow_mut().take() else { return false };
        drop(view);
        drop(window);
        emit("owner_released");
        if send.send(()).is_err() { return false }
        if !matches!(worker.join(), Ok(Ok(()))) { return false }
        emit("worker_joined");
        true
    })
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().expect("case");
    let saved = PathBuf::from(args.next().expect("worker output"));
    assert!(args.next().is_none());
    assert!(mode == "clean" || mode == "veto");
    let veto = mode == "veto";
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new().with_title("GH451 disposable fixture").build(&event_loop).expect("window");
    let view = WebViewBuilder::new().with_html("<html><body>GH451 disposable document</body></html>").build(&window).expect("webview");
    let native = window.ns_window();
    let (send, recv) = mpsc::channel();
    let worker = thread::spawn(move || -> std::io::Result<()> {
        recv.recv().map_err(std::io::Error::other)?;
        let mut f = File::create(saved)?;
        f.write_all(b"fixture document saved\n")?;
        f.sync_all()
    });
    OWNER.with(|slot| *slot.borrow_mut() = Some(Owner {view, window, send, worker}));
    assert!(unsafe { fixture_install(native, veto) }, "test-only delegate registration");
    event_loop.run(move |event, _, control| {
        *control = ControlFlow::Wait;
        match event {
            Event::NewEvents(tao::event::StartCause::Init) => unsafe { fixture_ready() },
            Event::LoopDestroyed => emit("loop_destroyed"),
            _ => ()
        }
    });
}
