//! Fixed native observation for an admitted original Windows view, never a page command.
#![deny(unsafe_op_in_unsafe_fn)]
use super::boundary::{FailureSink, boundary};
use crate::webview2::{
    WindowsLoopEvent, native_text::copy_native_text, original_navigation::OriginalNavigation,
};
use serde::Deserialize;
use std::rc::Rc;
use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2CallDevToolsProtocolMethodCompletedHandler,
    ICoreWebView2CallDevToolsProtocolMethodCompletedHandler_Impl, ICoreWebView2Settings5,
};
use windows::Win32::Foundation::E_UNEXPECTED;
use windows::core::{BOOL, HRESULT, Interface as _, PCWSTR, implement, w};

const METRICS_LIMIT: usize = 16 * 1024;

#[allow(unsafe_code)] // Fixed Settings5 setter and readback on the selected creating-STA view.
pub(in crate::webview2) fn disable_before_navigation(
    view: &ICoreWebView2,
) -> windows::core::Result<()> {
    let mut enabled = BOOL(1);
    // SAFETY: the authenticated builder retains this view on its STA. The BOOL out-parameter lives through the getter.
    unsafe {
        let settings: ICoreWebView2Settings5 = view.Settings()?.cast()?;
        settings.SetIsPinchZoomEnabled(false)?;
        settings.IsPinchZoomEnabled(&raw mut enabled)?;
    }
    if enabled.as_bool() {
        return Err(E_UNEXPECTED.into());
    }
    Ok(())
}

#[derive(Deserialize)]
struct Metrics {
    #[serde(rename = "cssVisualViewport")]
    viewport: Viewport,
}
#[derive(Deserialize)]
struct Viewport {
    scale: f64,
}

fn has_unit_scale(text: &str) -> bool {
    serde_json::from_str::<Metrics>(text)
        .is_ok_and(|metrics| metrics.viewport.scale.to_bits() == 1.0_f64.to_bits())
}

pub(super) fn physically_drained(custody: &Rc<()>) -> bool {
    Rc::strong_count(custody) == 1
}

#[allow(unsafe_code)] // Fixed read-only CDP operation on the creating STA, never caller data.
pub(super) fn submit(
    view: &ICoreWebView2,
    navigation: &std::cell::RefCell<OriginalNavigation>,
    stamp: crate::renderer_contract::NativeDocumentStamp,
    proxy: &EventLoopProxy<WindowsLoopEvent>,
    sink: &FailureSink,
    custody: &std::rc::Weak<()>,
) -> windows::core::Result<()> {
    let Some(read) = navigation
        .try_borrow_mut()
        .map_err(|_| E_UNEXPECTED)?
        .begin_unit_pinch_read(stamp, std::time::Instant::now())
        .map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG))?
    else {
        return Ok(());
    };
    let callback_read = Rc::clone(&read);
    let callback_proxy = proxy.clone();
    let report = sink.clone();
    let handler = completion(
        custody.upgrade().ok_or(E_UNEXPECTED)?,
        Box::new(move |valid| callback_read.complete(valid)),
        Box::new(move || {
            callback_proxy
                .send_event(WindowsLoopEvent::OriginalWake)
                .map_err(|_| windows::core::Error::from(E_UNEXPECTED))
        }),
        Box::new(move |detail| report.latch(detail)),
    );
    // SAFETY: native view and handler are retained through submission. Neither method nor arguments are externally selectable.
    unsafe { view.CallDevToolsProtocolMethod(w!("Page.getLayoutMetrics"), w!("{}"), &handler) }?;
    read.submitted();
    proxy
        .send_event(WindowsLoopEvent::OriginalWake)
        .map_err(|_| windows::core::Error::from(E_UNEXPECTED))
}

#[allow(unsafe_code)] // The pinned COM macro and bounded borrowed-string read are confined to this constructor.
#[expect(
    clippy::ref_as_ptr,
    clippy::inline_always,
    reason = "The pinned windows-implement macro generates this reviewed COM vtable."
)]
fn completion(
    custody: Rc<()>,
    observed: Box<dyn Fn(bool)>,
    wake: Box<dyn Fn() -> windows::core::Result<()>>,
    failed: Box<dyn Fn(&'static str)>,
) -> ICoreWebView2CallDevToolsProtocolMethodCompletedHandler {
    #[implement(ICoreWebView2CallDevToolsProtocolMethodCompletedHandler, Agile = false)]
    struct Completed {
        custody: Option<Rc<()>>,
        observed: Box<dyn Fn(bool)>,
        wake: Box<dyn Fn() -> windows::core::Result<()>>,
        failed: Box<dyn Fn(&'static str)>,
    }
    impl Drop for Completed {
        fn drop(&mut self) {
            // This is the COM object's final Release. A logical callback result cannot release this hold.
            drop(self.custody.take());
            let _ = boundary(&*self.failed, || {
                if (self.wake)().is_err() {
                    (self.failed)("native measurement release lost the original UI wake");
                }
                Ok(())
            });
        }
    }
    impl ICoreWebView2CallDevToolsProtocolMethodCompletedHandler_Impl for Completed_Impl {
        fn Invoke(&self, status: HRESULT, result: &PCWSTR) -> windows::core::Result<()> {
            boundary(&*self.failed, || {
                let valid = status.is_ok() && !result.is_null() && {
                    // SAFETY: WebView2 lends this NUL-terminated string only for Invoke. The shared copier bounds UTF16 and UTF8 before allocation.
                    unsafe {
                        copy_native_text(*result, METRICS_LIMIT, METRICS_LIMIT, |_, _| Ok(()))
                    }
                    .is_ok_and(|(text, ())| has_unit_scale(&text))
                };
                (self.observed)(valid);
                (self.wake)().inspect_err(|_| {
                    (self.failed)("unit pinch measurement lost its original UI wake");
                })
            })
        }
    }
    Completed {
        custody: Some(custody),
        observed,
        wake,
        failed,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::{completion, has_unit_scale};
    use std::rc::Rc;
    use windows::core::Interface as _;

    #[test]
    fn native_completion_is_sta_only_and_holds_drain_through_final_com_release() {
        use windows::Win32::Foundation::E_NOINTERFACE;
        use windows::Win32::System::Com::IAgileObject;
        let custody = Rc::new(());
        let handler = completion(
            Rc::clone(&custody),
            Box::new(|_| {}),
            Box::new(|| Ok(())),
            Box::new(|_| {}),
        );
        assert_eq!(
            handler.cast::<IAgileObject>().unwrap_err().code(),
            E_NOINTERFACE
        );
        let held = handler.clone();
        drop(handler);
        assert!(!super::physically_drained(&custody));
        drop(held);
        assert!(super::physically_drained(&custody));
    }

    #[test]
    fn only_the_unambiguous_css_visual_scale_qualifies() {
        assert!(has_unit_scale(
            r#"{"cssVisualViewport":{"scale":1,"zoom":2},"visualViewport":{"scale":3}}"#
        ));
        for invalid in [
            r#"{"visualViewport":{"scale":1}}"#,
            r#"{"cssVisualViewport":{"zoom":1}}"#,
            r#"{"cssVisualViewport":{"scale":2}}"#,
            r#"{"cssVisualViewport":{"scale":1,"scale":2}}"#,
            r#"{"cssVisualViewport":{"scale":"1"}}"#,
            r#"{"cssVisualViewport":{"scale":1},"cssVisualViewport":{"scale":2}}"#,
        ] {
            assert!(!has_unit_scale(invalid), "{invalid}");
        }
    }
}
