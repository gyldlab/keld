//! Exact `MenuOnly` pairing under the installed admission owner.
//! Host and Guardian must each supply independently verified actual measurements
//! and separately approved expected pins; caller facts are never a trust root.
use sha2::{Digest, Sha256};

// Disabled C1 verification extraction. No installed admission or reader route.
#[cfg(test)]
mod c1_verifier;

/// Fixed digest order for a versioned, non-self-referential pairing receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_session) struct MenuOnlyPairPins {
    pub host: [u8; 32],
    pub guardian: [u8; 32],
    pub cli: [u8; 32],
    pub bun: [u8; 32],
    pub bootstrap: [u8; 32],
    pub boot_descriptor: [u8; 32],
    pub graph: [u8; 32],
    pub package_manifest: [u8; 32],
    pub npm_lock: [u8; 32],
    pub electron_tree: [u8; 32],
    pub api_tree: [u8; 32],
    pub kipc_tree: [u8; 32],
    pub permissions: [u8; 32],
    pub resource_policy: [u8; 32],
}

/// Runtime observations never contain a historical CLI measurement.
/// This type is distinct from the complete independently attested tuple.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_session) struct MenuOnlyRuntimePins {
    pub host: [u8; 32],
    pub guardian: [u8; 32],
    pub bun: [u8; 32],
    pub bootstrap: [u8; 32],
    pub boot_descriptor: [u8; 32],
    pub graph: [u8; 32],
    pub package_manifest: [u8; 32],
    pub npm_lock: [u8; 32],
    pub electron_tree: [u8; 32],
    pub api_tree: [u8; 32],
    pub kipc_tree: [u8; 32],
    pub permissions: [u8; 32],
    pub resource_policy: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HistoricalCli([u8; 32]);

const DOMAIN: &[u8] = b"keld-gh451-menu-only-pair/v1\0";

impl MenuOnlyPairPins {
    fn runtime_pins(&self) -> MenuOnlyRuntimePins {
        MenuOnlyRuntimePins {
            host: self.host,
            guardian: self.guardian,
            bun: self.bun,
            bootstrap: self.bootstrap,
            boot_descriptor: self.boot_descriptor,
            graph: self.graph,
            package_manifest: self.package_manifest,
            npm_lock: self.npm_lock,
            electron_tree: self.electron_tree,
            api_tree: self.api_tree,
            kipc_tree: self.kipc_tree,
            permissions: self.permissions,
            resource_policy: self.resource_policy,
        }
    }

    /// Hash the fixed-width, ordered owner-selected digests. The boot descriptor
    /// itself contains no pair digest, so no circular self-qualification exists.
    pub(in crate::app_session) fn digest(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN);
        for bytes in [
            self.host,
            self.guardian,
            self.cli,
            self.bun,
            self.bootstrap,
            self.boot_descriptor,
            self.graph,
            self.package_manifest,
            self.npm_lock,
            self.electron_tree,
            self.api_tree,
            self.kipc_tree,
            self.permissions,
            self.resource_policy,
        ] {
            hasher.update(bytes);
        }
        hasher.finalize().into()
    }
}

/// Independent approval and CLI provenance are not installed app data.
/// Fields are private to this owner: neither boot/launch JSON nor an app
/// link can construct this value.
#[derive(Debug)]
pub(in crate::app_session) struct MenuOnlyApproval {
    approved: MenuOnlyPairPins,
    historical_cli: HistoricalCli,
}

/// Opaque runtime proof; only the approval owner can construct it after
/// comparing all measured pins. It has no Deserialize or public constructor.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app_session) struct VerifiedMenuOnlyPair {
    pins: MenuOnlyPairPins,
}

/// No approved post-build pair/CLI provenance carrier exists in boot-6 or
/// the installed role protocol. Keep selection absent, not a caller flag.
/// Do not populate this by embedding the final executable's own hash in it,
/// or by trusting a developer-signed app's self-consistent manifest.
/// A separately reviewed, independent qualification owner must supply it.
pub(in crate::app_session) fn selected_approval() -> Option<&'static MenuOnlyApproval> {
    None
}

impl MenuOnlyApproval {
    /// Compare current measurements only. Historical CLI evidence belongs to
    /// the independent qualification owner, never the current runtime view.
    /// This pre-C pairing stays nonselected until the signed-record owner and
    /// final record-bound codec are integrated and independently reviewed.
    pub(in crate::app_session) fn qualify_runtime(
        &self,
        actual: &MenuOnlyRuntimePins,
    ) -> Option<VerifiedMenuOnlyPair> {
        if self.approved.runtime_pins() != *actual || self.historical_cli.0 != self.approved.cli {
            return None;
        }
        Some(VerifiedMenuOnlyPair {
            pins: self.approved,
        })
    }

    // Preserve the old synthetic fixture's full tuple checks without claiming
    // the installed process observed historical CLI bytes.
    #[cfg(test)]
    pub(super) fn qualify(&self, fixture: &MenuOnlyPairPins) -> Option<VerifiedMenuOnlyPair> {
        if fixture.cli != self.historical_cli.0 {
            return None;
        }
        self.qualify_runtime(&fixture.runtime_pins())
    }

    #[cfg(test)]
    pub(super) fn test_only(approved: &MenuOnlyPairPins, historical_cli: [u8; 32]) -> Self {
        Self {
            approved: *approved,
            historical_cli: HistoricalCli(historical_cli),
        }
    }
}

impl VerifiedMenuOnlyPair {
    pub(super) fn pair_sha256(&self) -> [u8; 32] {
        self.pins.digest()
    }

    pub(super) const fn permissions_sha256(&self) -> [u8; 32] {
        self.pins.permissions
    }

    /// Compare the caller's observations with already-qualified retained facts.
    /// This is never used to acquire authority from those observations.
    pub(super) fn matches_descriptor(
        &self,
        stated_pair: [u8; 32],
        stated_permissions: [u8; 32],
        stated_graph: [u8; 32],
        stated_resource_policy: [u8; 32],
    ) -> bool {
        matches_menu_only_pair(
            &self.pins,
            &self.pins,
            stated_pair,
            stated_permissions,
            stated_graph,
            stated_resource_policy,
        )
    }
}

/// Closed, bounded equality check, not provenance acquisition or product admission.
pub(in crate::app_session) fn matches_menu_only_pair(
    approved: &MenuOnlyPairPins,
    actual: &MenuOnlyPairPins,
    stated_pair: [u8; 32],
    stated_permissions: [u8; 32],
    stated_graph: [u8; 32],
    stated_resource_policy: [u8; 32],
) -> bool {
    approved == actual
        && stated_pair == actual.digest()
        && stated_permissions == actual.permissions
        && stated_graph == actual.graph
        && stated_resource_policy == actual.resource_policy
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> MenuOnlyPairPins {
        MenuOnlyPairPins {
            host: [1; 32],
            guardian: [2; 32],
            cli: [3; 32],
            bun: [4; 32],
            bootstrap: [5; 32],
            boot_descriptor: [6; 32],
            graph: [7; 32],
            package_manifest: [8; 32],
            npm_lock: [9; 32],
            electron_tree: [10; 32],
            api_tree: [11; 32],
            kipc_tree: [12; 32],
            permissions: [13; 32],
            resource_policy: [14; 32],
        }
    }
    fn admitted(a: &MenuOnlyPairPins, b: &MenuOnlyPairPins) -> bool {
        matches_menu_only_pair(a, b, b.digest(), b.permissions, b.graph, b.resource_policy)
    }
    #[test]
    fn pair_order_and_domain_are_literal() {
        let p = fixture();
        // Independent Python hashlib over the fixed domain and 14 literal blocks.
        assert_eq!(
            p.digest(),
            [
                99, 55, 101, 15, 193, 220, 147, 141, 11, 70, 133, 143, 0, 4, 245, 141, 75, 130,
                213, 76, 92, 207, 138, 59, 42, 130, 44, 134, 34, 44, 125, 188
            ]
        );
        assert!(admitted(&p, &p));
        let mut swapped = p;
        std::mem::swap(&mut swapped.api_tree, &mut swapped.kipc_tree);
        assert!(!admitted(&p, &swapped));
    }
    #[test]
    fn every_changed_component_refuses_even_with_self_consistent_new_pair() {
        let p = fixture();
        let changes: [fn(&mut MenuOnlyPairPins); 14] = [
            |x| x.host[0] ^= 1,
            |x| x.guardian[0] ^= 1,
            |x| x.cli[0] ^= 1,
            |x| x.bun[0] ^= 1,
            |x| x.bootstrap[0] ^= 1,
            |x| x.boot_descriptor[0] ^= 1,
            |x| x.graph[0] ^= 1,
            |x| x.package_manifest[0] ^= 1,
            |x| x.npm_lock[0] ^= 1,
            |x| x.electron_tree[0] ^= 1,
            |x| x.api_tree[0] ^= 1,
            |x| x.kipc_tree[0] ^= 1,
            |x| x.permissions[0] ^= 1,
            |x| x.resource_policy[0] ^= 1,
        ];
        for change in changes {
            let mut altered = p;
            change(&mut altered);
            assert!(!admitted(&p, &altered));
        }
    }
    #[test]
    fn current_measurements_never_supply_historical_cli_evidence() {
        let p = fixture();
        let observed = p.runtime_pins();
        let valid = MenuOnlyApproval::test_only(&p, p.cli);
        assert_eq!(
            valid.qualify_runtime(&observed).unwrap().pair_sha256(),
            p.digest()
        );
        let absent = MenuOnlyApproval::test_only(&p, [0; 32]);
        assert!(absent.qualify_runtime(&observed).is_none());
        let mut changed = observed;
        changed.resource_policy[0] ^= 1;
        assert!(valid.qualify_runtime(&changed).is_none());
        assert!(selected_approval().is_none());
    }
    #[test]
    fn changed_launch_fact_digests_refuse_without_grant() {
        let p = fixture();
        assert!(!matches_menu_only_pair(
            &p,
            &p,
            [0; 32],
            p.permissions,
            p.graph,
            p.resource_policy
        ));
        assert!(!matches_menu_only_pair(
            &p,
            &p,
            p.digest(),
            [0; 32],
            p.graph,
            p.resource_policy
        ));
        assert!(!matches_menu_only_pair(
            &p,
            &p,
            p.digest(),
            p.permissions,
            [0; 32],
            p.resource_policy
        ));
        assert!(!matches_menu_only_pair(
            &p,
            &p,
            p.digest(),
            p.permissions,
            p.graph,
            [0; 32]
        ));
    }
}
