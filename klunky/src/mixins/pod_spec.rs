use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::api::apps::v1::StatefulSet;
use k8s_openapi::api::batch::v1::Job;
use k8s_openapi::api::core::v1::Pod;
use k8s_openapi::api::core::v1::PodSpec;
use k8s_openapi::api::core::v1::PodTemplateSpec;

use crate::default;

/// Provide mutable access to a given k8s resource's inner [`PodSpec`]s. [`HasPodSpec`] is the
/// basis for many of `klunky`'s mixin traits -- if it's implemented for a given type, then in all
/// likelihood then it's possible to make use of most mixin traits on that type.
pub trait HasPodSpec {
    /// Returns a mutable reference to the resource's inner [`PodSpec`].
    fn get_pod_spec_mut(&mut self) -> &mut PodSpec;

    /// Applies a closure to the resource's inner [`PodSpec`].
    fn update_pod_spec(&mut self, mut f: impl FnMut(&mut PodSpec)) {
        let ps = self.get_pod_spec_mut();
        f(ps);
    }
}

impl<T> HasPodSpec for T
where
    T: HasPodTemplateSpec,
{
    fn get_pod_spec_mut(&mut self) -> &mut PodSpec {
        let ps = self
            .get_pod_template_spec_mut()
            .spec
            .get_or_insert_with(default);
        ps.init_containers.get_or_insert_with(default);
        ps.volumes.get_or_insert_with(default);
        ps
    }
}

impl HasPodSpec for Pod {
    fn get_pod_spec_mut(&mut self) -> &mut PodSpec {
        let ps = self.spec.get_or_insert_with(default);
        ps.init_containers.get_or_insert_with(default);
        ps.volumes.get_or_insert_with(default);
        ps
    }
}

/// Provide mutable access to a given k8s resource's inner [`PodTemplateSpec`]s.
/// [`HasPodTemplateSpec`] is the basis for many of `klunky`'s mixin traits -- if it's implemented
/// for a given type, then in all likelihood then it's possible to make use of most mixin traits on
/// that type.
pub trait HasPodTemplateSpec {
    /// Returns a mutable reference to the resource's inner [`PodTemplateSpec`].
    fn get_pod_template_spec_mut(&mut self) -> &mut PodTemplateSpec;
}

impl HasPodTemplateSpec for Deployment {
    fn get_pod_template_spec_mut(&mut self) -> &mut PodTemplateSpec {
        &mut self.spec.get_or_insert_with(default).template
    }
}

impl HasPodTemplateSpec for Job {
    fn get_pod_template_spec_mut(&mut self) -> &mut PodTemplateSpec {
        &mut self.spec.get_or_insert_with(default).template
    }
}

impl HasPodTemplateSpec for StatefulSet {
    fn get_pod_template_spec_mut(&mut self) -> &mut PodTemplateSpec {
        &mut self.spec.get_or_insert_with(default).template
    }
}

pub mod pod_spec_ext {
    use k8s_openapi::api::core::v1::{
        Affinity, LocalObjectReference, PodDNSConfig, PodDNSConfigOption, PodSecurityContext,
        PodSpec, Toleration, Volume,
    };
    use k8s_openapi::DeepMerge;

    use super::super::containers::HTTPProbe;
    use crate::default;

    /// Extension methods for configuring a [`PodSpec`].
    pub trait PodSpecExt {
        /// Adds a DNS configuration option.
        fn push_dns_config_option(
            &mut self,
            name: impl Into<String>,
            value: impl Into<String>,
        ) -> &mut Self;

        /// Sets the pod's service account name.
        fn set_service_account(&mut self, name: impl Into<String>) -> &mut Self;

        /// Sets the pod-level security context.
        fn set_security_context(&mut self, ctx: PodSecurityContext) -> &mut Self;

        /// Sets whether containers in the pod share a PID namespace.
        fn set_share_process_namespace(&mut self, b: bool) -> &mut Self;

        /// Sets the termination grace period in seconds.
        fn set_termination_grace_period_seconds(&mut self, v: u32) -> &mut Self;

        /// Sets the pod's DNS configuration.
        fn set_dns_config(&mut self, cfg: PodDNSConfig) -> &mut Self;

        /// Merges an affinity rule into the pod spec.
        fn push_affinity(&mut self, affinity: Affinity) -> &mut Self;

        /// Collects HTTP readiness probes from all containers.
        fn get_readiness_probes(&mut self) -> Vec<HTTPProbe>;

        /// Adds a volume to the pod spec.
        fn push_volume(&mut self, volume: Volume) -> &mut Self;

        /// Adds a toleration to the pod spec.
        fn push_toleration(&mut self, toleration: Toleration) -> &mut Self;

        /// Adds an image pull secret to the pod spec.
        fn push_image_pull_secret(&mut self, secret: impl Into<String>) -> &mut Self;
    }

    impl PodSpecExt for PodSpec {
        fn push_dns_config_option(
            &mut self,
            name: impl Into<String>,
            value: impl Into<String>,
        ) -> &mut Self {
            self.dns_config
                .get_or_insert_with(default)
                .options
                .get_or_insert_with(default)
                .push(PodDNSConfigOption {
                    name: Some(name.into()),
                    value: Some(value.into()),
                });
            self
        }

        fn set_service_account(&mut self, name: impl Into<String>) -> &mut Self {
            // service_account is deprecated but we may as well set it anyway as long as k8s
            // openapi includes it
            let name = name.into();
            self.service_account_name = Some(name);
            self
        }

        fn set_security_context(&mut self, ctx: PodSecurityContext) -> &mut Self {
            self.security_context = Some(ctx);
            self
        }

        fn set_share_process_namespace(&mut self, b: bool) -> &mut Self {
            self.share_process_namespace = Some(b);
            self
        }

        fn set_termination_grace_period_seconds(&mut self, v: u32) -> &mut Self {
            self.termination_grace_period_seconds = Some(v as i64);
            self
        }

        fn set_dns_config(&mut self, cfg: PodDNSConfig) -> &mut Self {
            self.dns_config = Some(cfg);
            self
        }

        fn push_affinity(&mut self, affinity: Affinity) -> &mut Self {
            self.affinity
                .get_or_insert_with(default)
                .merge_from(affinity);
            self
        }

        fn get_readiness_probes(&mut self) -> Vec<HTTPProbe> {
            self.containers
                .iter()
                .filter_map(|c| {
                    c.readiness_probe
                        .as_ref()
                        .map(|p| p.http_get.as_ref().map(HTTPProbe::from))
                })
                .flatten()
                .collect()
        }

        fn push_volume(&mut self, volume: Volume) -> &mut Self {
            self.volumes.get_or_insert_with(default).push(volume);

            self
        }

        fn push_toleration(&mut self, toleration: Toleration) -> &mut Self {
            self.tolerations
                .get_or_insert_with(default)
                .push(toleration);
            self
        }

        fn push_image_pull_secret(&mut self, secret: impl Into<String>) -> &mut Self {
            self.image_pull_secrets
                .get_or_insert_with(default)
                .push(LocalObjectReference {
                    name: secret.into(),
                });
            self
        }
    }
}

pub use pod_spec_ext::*;
