use serde::Deserialize;

use klunky::mixins::{
    containers::HasContainers, envvars::EnvVarsMixin, metadata::HasMetadata,
    pod_spec::HasPodTemplateSpec,
};

/// Configuration for HashiCorp Vault agent sidecar injection.
#[derive(Clone, Debug, Deserialize)]
pub struct VaultConfig {
    pub role: String,
    pub enable_cache: Option<bool>,
    pub agent_requests_mem: Option<String>,
    pub agent_limits_mem: Option<String>,
    pub agent_requests_cpu: Option<String>,
    pub agent_limits_cpu: Option<String>,
}

impl VaultConfig {
    pub(crate) fn apply<T: HasMetadata + HasContainers + EnvVarsMixin + HasPodTemplateSpec>(
        &self,
        resource: &mut T,
    ) {
        let mut annotations = vec![
            ("vault.hashicorp.com/agent-init-first", "true"),
            ("vault.hashicorp.com/agent-inject", "true"),
            ("vault.hashicorp.com/role", self.role.as_str()),
        ];

        if self.enable_cache.is_some_and(|v| v) {
            annotations.push(("vault.hashicorp.com/agent-cache-enable", "true"));
        }

        if let Some(agent_requests_mem) = self.agent_requests_mem.as_ref() {
            annotations.push((
                "vault.hashicorp.com/agent-requests-mem",
                agent_requests_mem.as_str(),
            ));
        }
        if let Some(agent_limits_mem) = self.agent_limits_mem.as_ref() {
            annotations.push((
                "vault.hashicorp.com/agent-limits-mem",
                agent_limits_mem.as_str(),
            ));
        }

        if let Some(agent_requests_cpu) = self.agent_requests_cpu.as_ref() {
            annotations.push((
                "vault.hashicorp.com/agent-requests-cpu",
                agent_requests_cpu.as_str(),
            ));
        }
        if let Some(agent_limits_cpu) = self.agent_limits_cpu.as_ref() {
            annotations.push((
                "vault.hashicorp.com/agent-limits-cpu",
                agent_limits_cpu.as_str(),
            ));
        }

        resource
            .get_pod_template_spec_mut()
            .append_annotations(&annotations);
    }
}
