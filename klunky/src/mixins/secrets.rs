use k8s_openapi::api::core::v1::LocalObjectReference;

use super::pod_spec::HasPodSpec;
use crate::default;

/// Methods for adding image pull secrets to a pod spec.
pub trait AddImagePullSecretMixin {
    /// Adds an image pull secret reference to the resource's pod spec.
    fn add_image_pull_secret(self, secret_name: impl Into<String>) -> Self;
}

impl<T> AddImagePullSecretMixin for T
where
    T: HasPodSpec,
{
    fn add_image_pull_secret(mut self, secret_name: impl Into<String>) -> Self {
        let lor = LocalObjectReference {
            name: secret_name.into(),
        };
        self.get_pod_spec_mut()
            .image_pull_secrets
            .get_or_insert_with(default)
            .push(lor);

        self
    }
}
