use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::apimachinery::pkg::util::intstr::IntOrString;

use super::PercentOrCount;
use crate::default;

pub trait DeploymentExt {
    fn set_min_ready_seconds(&mut self, v: u32) -> &mut Self;

    fn set_progress_deadline_seconds(&mut self, v: u32) -> &mut Self;

    fn set_replicas(&mut self, v: u32) -> &mut Self;

    fn set_revision_history_limit(&mut self, v: u32) -> &mut Self;

    fn set_rolling_update(
        &mut self,
        max_surge: Option<PercentOrCount>,
        max_unavailable: Option<u32>,
    ) -> &mut Self;

    fn insert_selector_match_label(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> &mut Self;
}

impl DeploymentExt for Deployment {
    fn set_min_ready_seconds(&mut self, v: u32) -> &mut Self {
        self.spec.get_or_insert_with(default).min_ready_seconds = Some(v as i32);
        self
    }

    fn set_progress_deadline_seconds(&mut self, v: u32) -> &mut Self {
        self.spec
            .get_or_insert_with(default)
            .progress_deadline_seconds = Some(v as i32);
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

    fn set_rolling_update(
        &mut self,
        max_surge: Option<PercentOrCount>,
        max_unavailable: Option<u32>,
    ) -> &mut Self {
        let strategy = self
            .spec
            .get_or_insert_with(default)
            .strategy
            .get_or_insert_with(default);
        //strategy.type_ = Some("RollingUpdate".to_string());

        let rolling_update = strategy.rolling_update.get_or_insert_with(default);
        rolling_update.max_surge = max_surge.map(From::from);
        rolling_update.max_unavailable = max_unavailable.map(|v| IntOrString::Int(v as i32));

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
}
