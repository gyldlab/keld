# Original Windows navigation callbacks
Owner/load: webview-windows-original-callbacks/always. Extends ../AGENTS.md.
- `unit_pinch.rs`: first selected STA view only. Settings5 pinch write/readback before navigation; one fixed read-only Page.getLayoutMetrics with bounded borrowed result. Retain native callback through final COM Release.
