//! Flutter framework service extensions (`ext.flutter.*`).
//!
//! Flutter has no protocol of its own: the framework registers its diagnostic
//! hooks as *service extensions* (`registerServiceExtension` in
//! `packages/flutter/lib/src/foundation/binding.dart`), which travel over the
//! same WebSocket and JSON-RPC framing as [`RpcMethod`](crate::RpcMethod) RPCs.
//! Three details differ from spec RPCs:
//!
//! * the payload is JSON encoded **inside the `data` string** of the response,
//!   so it has to be decoded twice (this module does that for you);
//! * arguments are always strings (`enabled=true`, `value=<uri>`, …);
//! * a failing framework callback answers with a service-extension error rather
//!   than a spec error code, and the message is the callback's exception.
//!
//! The names covered here are the stable subset IDEs and DevTools drive. The
//! framework registers ~70 more (widget inspector, layout explorer,
//! accessibility); call those with [`VmService::call_extension`] and the raw
//! `ext.flutter.*` name — [`VmService::is_flutter`] and
//! [`Isolate::extension_rpcs`](crate::Isolate) tell you which exist.

use serde_json::Value;

use crate::client::VmService;
use crate::error::{Error, Result};

/// Wire prefix of every Flutter framework service extension.
pub const EXT_PREFIX: &str = "ext.flutter.";

/// Boolean `ext.flutter.*` switches.
///
/// [`flutter_toggle`](VmService::flutter_toggle) reads one back,
/// [`set_flutter_toggle`](VmService::set_flutter_toggle) changes it. Several
/// only exist outside release builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FlutterToggle {
    /// Draws the size and alignment of every render box (`debugPaintSizeEnabled`).
    DebugPaint,
    /// Draws baselines behind text (`debugPaintBaselinesEnabled`).
    DebugPaintBaselinesEnabled,
    /// Repaints randomly coloured layers forever (`debugRepaintRainbowEnabled`).
    RepaintRainbow,
    /// Tints images that are drawn larger than their source (`debugInvertOversizedImages`).
    InvertOversizedImages,
    /// Disables every clip layer, making overflow visible.
    DebugDisableClipLayers,
    /// Disables physical shape layers.
    DebugDisablePhysicalShapeLayers,
    /// Disables opacity layers.
    DebugDisableOpacityLayers,
    /// Shows the performance overlay on top of the app (`showPerformanceOverlay`).
    ShowPerformanceOverlay,
    /// Reports every widget build to the timeline (`debugProfileBuildsEnabled`).
    ProfileWidgetBuilds,
    /// Same, limited to widgets whose build method the user wrote.
    ProfileUserWidgetBuilds,
    /// Reports render object paints to the timeline (`debugProfilePaintsEnabled`).
    ProfileRenderObjectPaints,
    /// Reports render object layout to the timeline (`debugProfileLayoutsEnabled`).
    ProfileRenderObjectLayouts,
    /// Reports platform channel traffic to the timeline (`debugProfilePlatformChannels`).
    ProfilePlatformChannels,
    /// Shows the debug banner in debug builds (`debugAllowBanner`).
    DebugAllowBanner,
}

impl FlutterToggle {
    /// Every toggle, handy for tooling.
    pub const ALL: &'static [FlutterToggle] = &[
        FlutterToggle::DebugPaint,
        FlutterToggle::DebugPaintBaselinesEnabled,
        FlutterToggle::RepaintRainbow,
        FlutterToggle::InvertOversizedImages,
        FlutterToggle::DebugDisableClipLayers,
        FlutterToggle::DebugDisablePhysicalShapeLayers,
        FlutterToggle::DebugDisableOpacityLayers,
        FlutterToggle::ShowPerformanceOverlay,
        FlutterToggle::ProfileWidgetBuilds,
        FlutterToggle::ProfileUserWidgetBuilds,
        FlutterToggle::ProfileRenderObjectPaints,
        FlutterToggle::ProfileRenderObjectLayouts,
        FlutterToggle::ProfilePlatformChannels,
        FlutterToggle::DebugAllowBanner,
    ];

    /// The extension name without the `ext.flutter.` prefix.
    pub const fn as_str(self) -> &'static str {
        match self {
            FlutterToggle::DebugPaint => "debugPaint",
            FlutterToggle::DebugPaintBaselinesEnabled => "debugPaintBaselinesEnabled",
            FlutterToggle::RepaintRainbow => "repaintRainbow",
            FlutterToggle::InvertOversizedImages => "invertOversizedImages",
            FlutterToggle::DebugDisableClipLayers => "debugDisableClipLayers",
            FlutterToggle::DebugDisablePhysicalShapeLayers => "debugDisablePhysicalShapeLayers",
            FlutterToggle::DebugDisableOpacityLayers => "debugDisableOpacityLayers",
            FlutterToggle::ShowPerformanceOverlay => "showPerformanceOverlay",
            FlutterToggle::ProfileWidgetBuilds => "profileWidgetBuilds",
            FlutterToggle::ProfileUserWidgetBuilds => "profileUserWidgetBuilds",
            FlutterToggle::ProfileRenderObjectPaints => "profileRenderObjectPaints",
            FlutterToggle::ProfileRenderObjectLayouts => "profileRenderObjectLayouts",
            FlutterToggle::ProfilePlatformChannels => "profilePlatformChannels",
            FlutterToggle::DebugAllowBanner => "debugAllowBanner",
        }
    }
}

impl std::fmt::Display for FlutterToggle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// `ext.flutter.*` extensions that print a tree and return it as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FlutterDump {
    /// Element tree with widget and element details (`debugDumpApp`).
    App,
    /// Focus tree (`debugDumpFocusTree`).
    FocusTree,
    /// Render object tree (`debugDumpRenderTree`).
    RenderTree,
    /// Layer tree (`debugDumpLayerTree`).
    LayerTree,
    /// Semantics tree in traversal order.
    SemanticsTree,
    /// Semantics tree in inverse hit-test order.
    SemanticsTreeInverseHitTestOrder,
}

impl FlutterDump {
    /// Every dump, handy for tooling.
    pub const ALL: &'static [FlutterDump] = &[
        FlutterDump::App,
        FlutterDump::FocusTree,
        FlutterDump::RenderTree,
        FlutterDump::LayerTree,
        FlutterDump::SemanticsTree,
        FlutterDump::SemanticsTreeInverseHitTestOrder,
    ];

    /// The extension name without the `ext.flutter.` prefix.
    pub const fn as_str(self) -> &'static str {
        match self {
            FlutterDump::App => "debugDumpApp",
            FlutterDump::FocusTree => "debugDumpFocusTree",
            FlutterDump::RenderTree => "debugDumpRenderTree",
            FlutterDump::LayerTree => "debugDumpLayerTree",
            FlutterDump::SemanticsTree => "debugDumpSemanticsTreeInTraversalOrder",
            FlutterDump::SemanticsTreeInverseHitTestOrder => {
                "debugDumpSemanticsTreeInInverseHitTestOrder"
            }
        }
    }
}

impl std::fmt::Display for FlutterDump {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl VmService {
    /// Whether the isolate hosts a Flutter app, i.e. registered any `ext.flutter.*`
    /// extension (`getIsolate`, no RPC of its own).
    pub async fn is_flutter(&self, isolate_id: &str) -> Result<bool> {
        let isolate = self.get_isolate(isolate_id).await?;
        Ok(isolate
            .extension_rpcs
            .iter()
            .any(|name| name.starts_with(EXT_PREFIX)))
    }

    /// Every `ext.flutter.*` name the isolate registered, for extensions this
    /// crate does not wrap (`getIsolate`).
    pub async fn flutter_extensions(&self, isolate_id: &str) -> Result<Vec<String>> {
        let isolate = self.get_isolate(isolate_id).await?;
        Ok(isolate
            .extension_rpcs
            .into_iter()
            .filter(|name| name.starts_with(EXT_PREFIX))
            .collect())
    }

    /// Current state of a toggle (`ext.flutter.debugPaint` without `enabled`).
    ///
    /// Reads back the framework's value, so this is cheap to poll after a
    /// caller-supplied [`set_flutter_toggle`](Self::set_flutter_toggle).
    pub async fn flutter_toggle(&self, isolate_id: &str, toggle: FlutterToggle) -> Result<bool> {
        let data = self
            .flutter_ext(isolate_id, toggle.as_str(), Vec::new())
            .await?;
        Ok(as_flag(data.get("enabled")))
    }

    /// Turns a toggle on or off (`ext.flutter.debugPaint` with `enabled`) and
    /// returns the value the framework reports afterwards.
    pub async fn set_flutter_toggle(
        &self,
        isolate_id: &str,
        toggle: FlutterToggle,
        enabled: bool,
    ) -> Result<bool> {
        let data = self
            .flutter_ext(
                isolate_id,
                toggle.as_str(),
                vec![("enabled", enabled.to_string())],
            )
            .await?;
        Ok(as_flag(data.get("enabled")))
    }

    /// Prints a tree and returns the text the framework produced
    /// (`ext.flutter.debugDumpApp` and friends).
    pub async fn dump_flutter(&self, isolate_id: &str, dump: FlutterDump) -> Result<String> {
        let data = self
            .flutter_ext(isolate_id, dump.as_str(), Vec::new())
            .await?;
        data.get("data")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                Error::Protocol(format!(
                    "{EXT_PREFIX}{} answered without a `data` string",
                    dump.as_str()
                ))
            })
    }

    /// Current animation speed factor of the isolate (`ext.flutter.timeDilation`).
    pub async fn time_dilation(&self, isolate_id: &str) -> Result<f64> {
        let data = self
            .flutter_ext(isolate_id, "timeDilation", Vec::new())
            .await?;
        as_f64(&data, "timeDilation")
    }

    /// Slows down or speeds up animations of the isolate
    /// (`ext.flutter.timeDilation` with the factor) and returns the applied value.
    pub async fn set_time_dilation(&self, isolate_id: &str, factor: f64) -> Result<f64> {
        let data = self
            .flutter_ext(
                isolate_id,
                "timeDilation",
                vec![("timeDilation", factor.to_string())],
            )
            .await?;
        as_f64(&data, "timeDilation")
    }

    /// Drops the framework's cache entry for an asset or font by URI
    /// (`ext.flutter.evict`) — the only way to reload an asset without a restart.
    pub async fn evict(&self, isolate_id: &str, uri: &str) -> Result<()> {
        self.flutter_ext(isolate_id, "evict", vec![("value", uri.to_owned())])
            .await
            .map(|_| ())
    }

    /// Calls an `ext.flutter.*` extension this module does not wrap and returns
    /// the decoded payload.
    pub async fn call_flutter_extension(
        &self,
        isolate_id: &str,
        name: &str,
        args: Vec<(&str, String)>,
    ) -> Result<Value> {
        self.flutter_ext(isolate_id, name.trim_start_matches(EXT_PREFIX), args)
            .await
    }

    // ---- plumbing --------------------------------------------------------

    async fn flutter_ext(
        &self,
        isolate_id: &str,
        name: &str,
        args: Vec<(&str, String)>,
    ) -> Result<Value> {
        let wire = format!("{EXT_PREFIX}{name}");
        let value = self.call_extension(isolate_id, &wire, args).await?;
        decode_extension_result(value)
    }
}

/// Unwraps a service-extension response: `Error` objects become [`Error::Vm`],
/// and the `data` string Flutter puts the payload in is JSON-decoded.
fn decode_extension_result(value: Value) -> Result<Value> {
    if value.get("type").and_then(Value::as_str) == Some("Error") {
        let err = serde_json::from_value(value)?;
        return Err(Error::Vm(Box::new(err)));
    }
    let Some(data) = value.get("data") else {
        return Ok(value);
    };
    Ok(match data {
        // Flutter: payload is `json.encode`d into this string.
        Value::String(raw) => {
            serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.clone()))
        }
        other => other.clone(),
    })
}

/// Extension answers carry booleans as the strings `"true"`/`"false"`.
fn as_flag(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(flag)) => flag == "true",
        _ => false,
    }
}

/// Numeric extensions answer with a double serialised as a string.
fn as_f64(data: &Value, key: &str) -> Result<f64> {
    match data.get(key) {
        Some(Value::Number(n)) => n
            .as_f64()
            .ok_or_else(|| Error::Protocol(format!("`{key}` is not a float"))),
        Some(Value::String(s)) => s
            .parse()
            .map_err(|_| Error::Protocol(format!("`{key}` is not a float: `{s}`"))),
        _ => Err(Error::Protocol(format!("answer has no `{key}` field"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wire_names_match_the_framework() {
        assert_eq!(FlutterToggle::ALL.len(), 14);
        assert_eq!(FlutterDump::ALL.len(), 6);
        assert_eq!(FlutterToggle::DebugPaint.as_str(), "debugPaint");
        assert_eq!(
            FlutterDump::SemanticsTree.as_str(),
            "debugDumpSemanticsTreeInTraversalOrder"
        );
        assert_eq!(
            format!("{EXT_PREFIX}{}", FlutterDump::App),
            "ext.flutter.debugDumpApp"
        );
    }

    #[test]
    fn decodes_the_string_payload_flutter_sends() {
        let raw = json!({
            "type": "_extensionType",
            "method": "ext.flutter.debugPaint",
            "data": "{\"enabled\":\"true\"}"
        });
        let data = decode_extension_result(raw).unwrap();
        assert!(as_flag(data.get("enabled")));
    }

    #[test]
    fn keeps_plain_string_payloads_and_object_payloads() {
        let plain = json!({ "type": "_extensionType", "data": "not json" });
        assert_eq!(
            decode_extension_result(plain).unwrap(),
            Value::String("not json".into())
        );
        let object = json!({ "type": "_extensionType", "data": { "enabled": "false" } });
        assert!(!as_flag(
            decode_extension_result(object).unwrap().get("enabled")
        ));
    }

    #[test]
    fn error_objects_become_vm_errors() {
        let error = json!({
            "type": "Error",
            "kind": "UnhandledException",
            "message": "boom",
            "exception": { "type": "@Instance", "id": "objects/1", "kind": "String", "valueAsString": "boom" },
            "stacktrace": { "type": "@Instance", "id": "objects/2", "kind": "String", "valueAsString": "" }
        });
        let err = decode_extension_result(error).unwrap_err();
        assert!(matches!(err, Error::Vm(_)));
    }

    #[test]
    fn numbers_arrive_as_strings() {
        let data = json!({ "timeDilation": "2.0" });
        assert_eq!(as_f64(&data, "timeDilation").unwrap(), 2.0);
        assert!(as_f64(&json!({}), "timeDilation").is_err());
    }
}
