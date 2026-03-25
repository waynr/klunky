use serde::Deserialize;

use klunky::{
    base,
    mixins::{
        containers::{ContainerExt, ContainerPort, HasContainers, ImagePullPolicy},
        envvars::EnvVarsMixin,
        pod_spec::HasPodTemplateSpec,
    },
};

/// Configuration for a SOCKS5 proxy sidecar container.
#[derive(Clone, Debug, Deserialize)]
pub struct Socks5ProxyConfig {
    port: u16,
}

impl Default for Socks5ProxyConfig {
    fn default() -> Self {
        Self { port: 1080 }
    }
}

impl Socks5ProxyConfig {
    pub(crate) fn apply<T: HasContainers + EnvVarsMixin + HasPodTemplateSpec>(
        &self,
        resource: &mut T,
    ) {
        let image = "serjs/go-socks5-proxy:v0.0.3";
        let mut ctr = base::container("socks", image);

        ctr.append_container_ports(vec![ContainerPort {
            container_port: self.port as i32,
            name: Some("socks".into()),
            ..Default::default()
        }])
        .set_image_pull_policy(ImagePullPolicy::IfNotPresent);

        resource.push_container(ctr);
    }
}
