use k8s_openapi::api::{apps::v1::StatefulSet, core::v1::PersistentVolumeClaim};

use super::PercentOrCount;
use crate::default;

/// Extension methods for configuring a [`StatefulSet`].
pub trait StatefulSetExt {
    /// Sets the minimum number of seconds a pod must be ready before being considered available.
    fn set_min_ready_seconds(&mut self, v: u32) -> &mut Self;

    /// Sets the desired number of replicas.
    fn set_replicas(&mut self, v: u32) -> &mut Self;

    /// Sets the number of old ReplicaSets to retain.
    fn set_revision_history_limit(&mut self, v: u32) -> &mut Self;

    /// Sets the governing headless service name.
    fn set_service_name(&mut self, v: impl Into<String>) -> &mut Self;

    /// Configures the rolling update strategy with optional max unavailable and partition.
    fn set_rolling_update(
        &mut self,
        max_unavailable: Option<PercentOrCount>,
        partition: Option<u32>,
    ) -> &mut Self;

    /// Adds a match label to the StatefulSet's selector.
    fn insert_selector_match_label(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> &mut Self;

    /// Adds a PersistentVolumeClaim template to the StatefulSet.
    fn push_pvc_template(&mut self, pvc: PersistentVolumeClaim) -> &mut Self;
}

impl StatefulSetExt for StatefulSet {
    fn set_min_ready_seconds(&mut self, v: u32) -> &mut Self {
        self.spec.get_or_insert_with(default).min_ready_seconds = Some(v as i32);
        self
    }

    fn set_replicas(&mut self, v: u32) -> &mut Self {
        self.spec.get_or_insert_with(default).replicas = Some(v as i32);
        self
    }

    fn set_revision_history_limit(&mut self, v: u32) -> &mut Self {
        self.spec.get_or_insert_with(default).revision_history_limit = Some(v as i32);
        self
    }

    fn set_service_name(&mut self, v: impl Into<String>) -> &mut Self {
        self.spec.get_or_insert_with(default).service_name = v.into();
        self
    }

    fn set_rolling_update(
        &mut self,
        max_unavailable: Option<PercentOrCount>,
        partition: Option<u32>,
    ) -> &mut Self {
        let update_strategy = self
            .spec
            .get_or_insert_with(default)
            .update_strategy
            .get_or_insert_with(default);
        update_strategy.type_ = Some("RollingUpdate".to_string());
        let rolling_update = update_strategy.rolling_update.get_or_insert_with(default);
        rolling_update.max_unavailable = max_unavailable.map(From::from);
        rolling_update.partition = partition.map(|v| v as i32);
        self
    }

    fn insert_selector_match_label(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> &mut Self {
        self.spec
            .get_or_insert_with(default)
            .selector
            .match_labels
            .get_or_insert_with(default)
            .insert(key.into(), value.into());
        self
    }

    fn push_pvc_template(&mut self, pvc: PersistentVolumeClaim) -> &mut Self {
        self.spec
            .get_or_insert_with(default)
            .volume_claim_templates
            .get_or_insert_with(default)
            .push(pvc);
        self
    }
}
