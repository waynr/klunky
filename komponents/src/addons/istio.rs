use serde::Deserialize;

use klunky::{
    mixins::{
        containers::HasContainers, envvars::EnvVarsMixin, metadata::HasMetadata,
        pod_spec::HasPodSpec, pod_spec::HasPodTemplateSpec, pod_spec::PodSpecExt,
    },
    reexports::k8s_openapi::{
        api::core::v1::{EmptyDirVolumeSource, Volume},
        apimachinery::pkg::api::resource::Quantity,
    },
};

/// Configuration for the Istio service mesh sidecar injection.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct IstioConfig {
    pub proxy_memory: Option<String>,
    pub proxy_memory_limit: Option<String>,
    pub proxy_cpu: Option<String>,
    pub proxy_cpu_limit: Option<String>,
    pub data_volume_size: Option<String>,
}

impl IstioConfig {
    pub(crate) fn apply<T: HasMetadata + HasContainers + EnvVarsMixin + HasPodTemplateSpec>(
        &self,
        resource: &mut T,
    ) {
        let mut annotations = vec![
            ("sidecar.istio.io/inject", "true"),
            ("traffic.sidecar.istio.io/excludeOutboundPorts", "5432"),
        ];

        if let Some(proxy_memory) = self.proxy_memory.as_ref() {
            annotations.push(("sidecar.istio.io/proxyMemory", proxy_memory.as_str()));
        }
        if let Some(proxy_memory_limit) = self.proxy_memory_limit.as_ref() {
            annotations.push((
                "sidecar.istio.io/proxyMemoryLimit",
                proxy_memory_limit.as_str(),
            ));
        }

        if let Some(proxy_cpu) = self.proxy_cpu.as_ref() {
            annotations.push(("sidecar.istio.io/proxyCPU", proxy_cpu.as_str()));
        }
        if let Some(proxy_cpu_limit) = self.proxy_cpu_limit.as_ref() {
            annotations.push(("sidecar.istio.io/proxyCPULimit", proxy_cpu_limit.as_str()));
        }

        resource
            .get_pod_template_spec_mut()
            .append_annotations(&annotations);

        if let Some(data_volume_size) = self.data_volume_size.clone() {
            resource.get_pod_spec_mut().push_volume(Volume {
                name: "istio-data".to_string(),
                empty_dir: Some(EmptyDirVolumeSource {
                    size_limit: Some(Quantity(data_volume_size)),
                    ..Default::default()
                }),
                ..Default::default()
            });
        }
    }
}
