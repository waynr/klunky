use serde::Deserialize;

use klunky::mixins::{
    containers::HasContainers, envvars::EnvVarsMixin, pod_spec::HasPodTemplateSpec,
};

/// Configuration for Jaeger distributed tracing.
#[derive(Clone, Debug, Deserialize)]
pub struct JaegerConfig {
    pub agent_port: u16,
    pub mode: String,
    pub service_name: String,
    pub container_name: String,
    pub debug_header_name: String,
    pub trace_header_name: String,
}

impl JaegerConfig {
    /// Creates a new Jaeger configuration with the given tracing parameters and a default agent port of 6831.
    pub fn new(
        mode: impl Into<String>,
        service_name: impl Into<String>,
        container_name: impl Into<String>,
        debug_header_name: impl Into<String>,
        trace_header_name: impl Into<String>,
    ) -> Self {
        Self {
            agent_port: 6831,
            mode: mode.into(),
            service_name: service_name.into(),
            container_name: container_name.into(),
            debug_header_name: debug_header_name.into(),
            trace_header_name: trace_header_name.into(),
        }
    }

    pub(crate) fn apply<T: HasContainers + EnvVarsMixin + HasPodTemplateSpec>(
        &self,
        resource: &mut T,
    ) {
        let container = resource
            .get_container_by_name(&self.container_name)
            .expect("must have a container matching the configured container_name");

        container
            .env_var("TRACES_EXPORTER", "jaeger")
            .env_var_from_field_ref("TRACES_EXPORTER_JAEGER_AGENT_HOST", "status.hostIP")
            .env_var(
                "TRACES_EXPORTER_JAEGER_AGENT_PORT",
                self.agent_port.to_string(),
            )
            .env_var(
                "TRACES_EXPORTER_JAEGER_DEBUG_NAME",
                &self.debug_header_name,
            )
            .env_var(
                "TRACES_EXPORTER_JAEGER_SERVICE_NAME",
                self.service_name.clone(),
            )
            .env_var("TRACES_EXPORTER_JAEGER_TAGS", format!("mode={}", self.mode))
            .env_var(
                "TRACES_EXPORTER_JAEGER_TRACE_CONTEXT_HEADER_NAME",
                &self.trace_header_name,
            )
            .env_var("TRACES_JAEGER_MAX_MSGS_PER_SECOND", "500");
    }
}
