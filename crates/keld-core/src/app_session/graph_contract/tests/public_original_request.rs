//! Test-only role transformation for the reviewed public original BrowserWindow.
//! The existing W6 request fixture owns the original page/Guard/Runtime flow.
//! This source cannot become a native qualification without a separately
//! reviewed W6 provider-root and immutable *new* three-tree pins.

const START: &str = "  if (command.startsWith(\"ROUTE_WINDOW \")) {";
const END: &str = "  } else if (command === \"ROUTE_REQUEST_NEGATIVES\") {";

const PUBLIC_WINDOW_HANDLER: &str = r#"
  if (command.startsWith("ROUTE_PUBLIC_WINDOW ")) {
    const request = JSON.parse(
      command.slice("ROUTE_PUBLIC_WINDOW ".length),
    ) as WindowRequest;
    if (request.variant === "CreateWithPreload") {
      assert.equal(BrowserWindow.getAllWindows().length, 0);
      // The public constructor must refuse an absent preload selector before
      // sending a native CreateWithPreload or reserving a real Host window.
      assert.throws(() => new BrowserWindow(), /KELD-COMPAT/);
      assert.equal(
        BrowserWindow.getAllWindows().length, 0,
        "invalid constructor caused a native window effect",
      );
      const created = new BrowserWindow({
        width: request.width,
        height: request.height,
        x: request.x ?? undefined,
        y: request.y ?? undefined,
        webPreferences: {
          preload: request.preload_absolute,
          additionalArguments: request.additional_arguments,
        },
      });
      const snapshots = getWindowSnapshots();
      assert.equal(snapshots.length, 1, "one real Host-created public window");
      window = snapshots[0]!.window;
      publicWindow = created;
      assert.equal(created.id, window.id);
      assert.equal(BrowserWindow.getAllWindows()[0], created);
      publicCreated = true;
      control.write("ROUTE_PUBLIC_WINDOW " + encode({
        variant: "Created", window,
        public_api: "BrowserWindow.constructor",
        missing_preload_refused_before_host: true,
      }) + "\n");
    } else if (request.variant === "LoadUrl") {
      assert.ok(publicWindow && window && publicCreated);
      assert.equal(request.window.id, window.id);
      assert.equal(BigInt(request.window.incarnation), window.incarnation);
      expectedUrl = request.uri;
      const before = getWindowSnapshot(window);
      // Invalid argument: the public method must reject locally.
      await assert.rejects(publicWindow.loadURL(""), /KELD-COMPAT/);
      assert.equal(getWindowSnapshot(window)?.document?.generation,
        before?.document?.generation, "local rejection navigated");
      publicLocalDenied = true;
      // Valid URL syntax outside the selected graph: the existing Host must
      // refuse, without a native commit or current-document displacement.
      await assert.rejects(
        publicWindow.loadURL("file:///C:/keld-not-selected/ungranted.html"),
        (error: unknown) => {
          const code = (error as { code?: unknown })?.code;
          return typeof code === "string" && code.startsWith("KELD-");
        },
      );
      assert.equal(getWindowSnapshot(window)?.document?.generation,
        before?.document?.generation, "Host refusal navigated");
      publicHostDenied = true;
      let promiseSettled = false;
      const pending = publicWindow.loadURL(request.uri);
      void pending.then(() => { promiseSettled = true; });
      await Promise.resolve();
      assert.equal(promiseSettled, false, "optimistic public Loaded");
      // A page-visible public event is not the native correlated Loaded reply.
      Reflect.apply(
        (publicWindow.webContents as unknown as {
          emit: (name: string) => boolean
        }).emit,
        publicWindow.webContents,
        ["did-finish-load"],
      );
      await Promise.resolve();
      assert.equal(promiseSettled, false, "event spoof settled public LoadUrl");
      publicNoEventShortcut = true;
      await pending;
      assert.equal(promiseSettled, true, "correlated native Loaded did not settle");
      publicLoaded = true;
      control.write("ROUTE_PUBLIC_WINDOW " + encode({
        variant: "Loaded",
        public_api: "BrowserWindow.loadURL",
        exact_correlated_native_loaded: true,
        no_optimistic_or_event_shortcut: true,
      }) + "\n");
    } else {
      throw new Error("unapproved public original-window operation");
    }
"#;

/// The only acceptable route for the public SDK mode is its actual exported
/// constructor and loadURL Promise; W6's original negative request callbacks
/// and the unchanged Core native controller still own the transport proof.
pub(super) fn stage_public_request_role(original: &str) -> String {
    assert_eq!(
        original.matches(START).count(),
        1,
        "W6 original raw Window control changed; stop public transformation"
    );
    assert_eq!(
        original.matches(END).count(),
        1,
        "W6 original request negative-controls boundary changed"
    );
    let (before, after_start) = original.split_once(START).expect("unique start");
    let (_, after) = after_start.split_once(END).expect("unique end");
    let mut source = format!("{before}{PUBLIC_WINDOW_HANDLER}{END}{after}");
    for (from, to) in [
        ("  invokeWindow,\n", ""),
        (
            "  getWindowSnapshot,\n",
            "  getWindowSnapshot,\n  getWindowSnapshots,\n",
        ),
        (
            "let window: WindowRef | undefined;",
            concat!(
                "let window: WindowRef | undefined;\n",
                "let publicWindow: BrowserWindow | undefined;\n",
                "let publicCreated = false;\n",
                "let publicLoaded = false;\n",
                "let publicLocalDenied = false;\n",
                "let publicHostDenied = false;\n",
                "let publicNoEventShortcut = false;"
            ),
        ),
        (
            "          b2_packed_transport_selected: b2TransportExecuted,",
            concat!(
                "          b2_packed_transport_selected: b2TransportExecuted,\n",
                "          b2_public_created: publicCreated,\n",
                "          b2_public_loaded: publicLoaded,\n",
                "          b2_public_local_refusal: publicLocalDenied,\n",
                "          b2_public_host_refusal: publicHostDenied,\n",
                "          b2_public_event_not_authority: publicNoEventShortcut,"
            ),
        ),
    ] {
        assert_eq!(
            source.matches(from).count(),
            1,
            "public SDK transformation anchor changed: {from}"
        );
        source = source.replacen(from, to, 1);
    }
    assert!(
        !source.contains("invokeWindow(")
            && !source.contains("ROUTE_WINDOW ")
            && source.contains("new BrowserWindow({")
            && source.contains("publicWindow.loadURL(request.uri)"),
        "public request must never call raw Host Create/LoadUrl"
    );
    source
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed_original() -> String {
        super::super::packed_request::stage_packed_original_request_role()
    }

    #[test]
    fn public_role_uses_actual_sdk_create_load_and_correlated_completion() {
        let public = stage_public_request_role(&packed_original());
        for needle in [
            "ROUTE_PUBLIC_WINDOW ",
            "const created = new BrowserWindow({",
            "const pending = publicWindow.loadURL(request.uri);",
            "await pending;",
            "exact_correlated_native_loaded: true",
            "assert.equal(promiseSettled, false, \"event spoof settled public LoadUrl\")",
            "publicWindow.loadURL(\"file:///C:/keld-not-selected/ungranted.html\")",
            "missing_preload_refused_before_host: true",
            "b2_public_host_refusal: publicHostDenied",
            "b2_public_local_refusal: publicLocalDenied",
            "ROUTE_REQUEST_NEGATIVES",
            "ROUTE_ARM_NATIVE_WM_CLOSE",
            "ROUTE_REQUEST_REPORT",
        ] {
            assert!(
                public.contains(needle),
                "missing genuine public contract: {needle}"
            );
        }
        assert!(!public.contains("invokeWindow("));
        assert!(!public.contains("ROUTE_WINDOW "));
        assert!(!public.contains("../../../../../../packages/@keld/"));
    }

    #[test]
    fn public_role_refuses_stale_or_duplicated_transform_boundaries() {
        let ordinary = packed_original();
        let removed = ordinary.replacen(START, "  if (false) {", 1);
        assert!(std::panic::catch_unwind(|| stage_public_request_role(&removed)).is_err());
        let doubled = format!("{ordinary}\n{END}\n");
        assert!(std::panic::catch_unwind(|| stage_public_request_role(&doubled)).is_err());
    }
}
