use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::SentinelKind;

/// "This object is gone" answer returned instead of the requested type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sentinel {
    pub kind: SentinelKind,
    #[serde(default)]
    pub value_as_string: String,
}

/// Deserializer for reference fields that may be absent.
///
/// The VM writes missing references either as `null` or as an `@Instance` of
/// kind `Null` (`{"_vmType":"null","type":"@Instance","kind":"Null",…}`,
/// seen on `library` of VM-internal classes); both mean "absent".
pub(crate) fn de_opt_ref<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    match Option::<Value>::deserialize(deserializer)? {
        None => Ok(None),
        Some(value)
            if value.get("type").and_then(Value::as_str) == Some("@Instance")
                && value.get("kind").and_then(Value::as_str) == Some("Null") =>
        {
            Ok(None)
        }
        Some(value) => T::deserialize(value)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

/// Protocol version spoken by the VM (`getVersion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub major: i64,
    pub minor: i64,
}

/// One protocol (core or a middleware extension such as DDS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Protocol {
    pub protocol_name: String,
    pub major: i64,
    pub minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolList {
    pub protocols: Vec<Protocol>,
}

/// Monotonic microsecond clock (`getVMTimelineMicros`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timestamp {
    pub timestamp: i64,
}

/// A `[origin, origin + extent]` window on the VM's monotonic microsecond clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeRange {
    pub origin_micros: i64,
    pub extent_micros: i64,
}

impl TimeRange {
    pub fn new(origin_micros: i64, extent_micros: i64) -> Self {
        Self {
            origin_micros,
            extent_micros,
        }
    }
}

/// Resulting `ExtensionData`/`TimelineEvent`: free-form JSON objects.
pub type JsonObject = serde_json::Map<String, Value>;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::Class;

    #[test]
    fn missing_library_is_none_for_both_wire_forms() {
        // `classes/5` in a real VM: the `Null` instance instead of `null`.
        let with_null_instance = json!({
            "id": "classes/5",
            "name": "Class",
            "library": {
                "_vmType": "null",
                "type": "@Instance",
                "kind": "Null",
                "fixedId": true,
                "id": "objects/null",
                "class": { "type": "@Class", "id": "classes/173", "name": "Null", "fixedId": true },
                "valueAsString": "null"
            }
        });
        let class: Class = serde_json::from_value(with_null_instance).unwrap();
        assert!(class.library.is_none());

        let with_null = json!({ "id": "classes/5", "name": "Class", "library": null });
        let class: Class = serde_json::from_value(with_null).unwrap();
        assert!(class.library.is_none());
    }

    #[test]
    fn a_real_library_ref_still_decodes() {
        let class: Class = serde_json::from_value(json!({
            "id": "classes/173",
            "name": "Null",
            "library": {
                "type": "@Library",
                "id": "libraries/@0150898",
                "name": "dart.core",
                "uri": "dart:core",
                "fixedId": true
            }
        }))
        .unwrap();
        let library = class.library.expect("library should decode");
        assert_eq!(library.uri, "dart:core");
        assert_eq!(library.name, "dart.core");
    }
}
