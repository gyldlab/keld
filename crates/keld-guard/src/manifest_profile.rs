//! The single explicit security-profile declaration and its authoring boundary.

use serde::{Deserialize, Deserializer, de::Error as _};
use serde_json::Value;

use crate::ProfileState;

/// Required disclosure for an explicit Legacy request; this is not a receipt.
pub const LEGACY_PROFILE_FORFEIT: &str = "legacy — zero-authority claim forfeited";

/// A requested security profile from the root permissions-manifest property.
///
/// This is policy data, not evidence that the requested runtime was admitted.
/// Omission is represented separately by `None`; `unverified` is not configurable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredProfile {
    /// Require the existing fail-closed OS-containment admission checks.
    Strict,
    /// Explicitly forfeit Keld's zero-ambient-authority containment claim.
    Legacy,
}

impl From<DeclaredProfile> for ProfileState {
    fn from(declared: DeclaredProfile) -> Self {
        match declared {
            DeclaredProfile::Strict => Self::Strict,
            DeclaredProfile::Legacy => Self::Legacy,
        }
    }
}

pub(super) fn deserialize_present<'de, D>(
    deserializer: D,
) -> Result<Option<DeclaredProfile>, D::Error>
where
    D: Deserializer<'de>,
{
    // Serde's field default handles omission. Do not deserialize Option here:
    // doing so would silently treat an explicit null as missing policy.
    // String deserialization also rejects an externally tagged enum object
    // such as {"legacy":null}, which is not this authoring grammar.
    let value = String::deserialize(deserializer)?;
    match value.as_str() {
        "strict" => Ok(Some(DeclaredProfile::Strict)),
        "legacy" => Ok(Some(DeclaredProfile::Legacy)),
        _ => Err(D::Error::custom(
            "root /profile must be exactly \"strict\" or \"legacy\"",
        )),
    }
}

pub(super) fn validate_root(value: &Value) -> Result<(), &'static str> {
    let Some(root) = value.as_object() else {
        return Err(
            "the permissions manifest must be a JSON object, not a positional array or scalar",
        );
    };
    // This exact selector belongs to build authoring, not permission policy.
    // Refuse its presence before Serde can discard an unknown root field.
    if root.contains_key("qualification") {
        return Err(
            "root /qualification is not a permissions field; use only keld.build.ts graphSource.qualification",
        );
    }
    if let Some(app) = root.get("app").and_then(Value::as_object) {
        if app.contains_key("profile") {
            return Err("/app/profile is not a security-profile location; use only root /profile");
        }
        if app.contains_key("qualification") {
            return Err(
                "/app/qualification is not a permissions field; use only keld.build.ts graphSource.qualification",
            );
        }
    }
    for (collection, profile_detail, qualification_detail) in [
        (
            "windows",
            "/windows/<window>/profile is not a security-profile location; use only root /profile",
            "/windows/<window>/qualification is not a permissions field; use only keld.build.ts graphSource.qualification",
        ),
        (
            "roles",
            "/roles/<role>/profile is not a security-profile location; use only root /profile",
            "/roles/<role>/qualification is not a permissions field; use only keld.build.ts graphSource.qualification",
        ),
    ] {
        if let Some(members) = root.get(collection).and_then(Value::as_object) {
            if members.values().any(|member| {
                member
                    .as_object()
                    .is_some_and(|object| object.contains_key("profile"))
            }) {
                return Err(profile_detail);
            }
            if members.values().any(|member| {
                member
                    .as_object()
                    .is_some_and(|object| object.contains_key("qualification"))
            }) {
                return Err(qualification_detail);
            }
        }
    }
    Ok(())
}
