use std::collections::BTreeMap;
use std::net::SocketAddr;

use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::api::apps::v1::StatefulSet;
use k8s_openapi::api::core::v1::PersistentVolumeClaim;
use k8s_openapi::api::core::v1::PodSecurityContext;
use klunky::default;
use klunky::reexports::k8s_openapi::api::core::v1::PodDNSConfig;
use klunky::reexports::k8s_openapi::api::core::v1::PodSpec;
use klunky::reexports::k8s_openapi::api::policy::v1::PodDisruptionBudget;
use klunky::reexports::k8s_openapi::api::policy::v1::PodDisruptionBudgetSpec;
use klunky::reexports::k8s_openapi::DeepMerge;
use klunky::reexports::kube::api::ObjectMeta;
use klunky::resourceset::ResourceSet;
use oci_spec::distribution::Reference;
use serde::Deserialize;
use url::Url;

use klunky::base;
use klunky::mixins::containers::ContainerExt;
use klunky::mixins::containers::ContainerPort;
use klunky::mixins::containers::HTTPProbe;
use klunky::mixins::containers::HasContainers;
use klunky::mixins::containers::VolumeMount;
use klunky::mixins::deployment::DeploymentExt;
use klunky::mixins::envvars::EnvVarsMixin;
use klunky::mixins::metadata::HasMetadata;
use klunky::mixins::persistent_volume::AccessMode;
use klunky::mixins::persistent_volume::PersistentVolumeClaimExt;
use klunky::mixins::pod_spec::HasPodSpec;
use klunky::mixins::pod_spec::HasPodTemplateSpec;
use klunky::mixins::pod_spec::PodSpecExt;
use klunky::mixins::stateful_set::StatefulSetExt;
use klunky::mixins::PercentOrCount;
use klunky::reexports::k8s_openapi;
use klunky::reexports::k8s_openapi::api::core::v1::Affinity;
use klunky::reexports::k8s_openapi::api::core::v1::Container;
use klunky::reexports::k8s_openapi::api::core::v1::Service;
use klunky::reexports::k8s_openapi::api::core::v1::ServicePort;
use klunky::reexports::k8s_openapi::api::core::v1::Toleration;

use crate::addons::istio::IstioConfig;
use crate::addons::jaeger::JaegerConfig;
use crate::addons::vault::VaultConfig;
use crate::deep_merge_option;
use crate::merge_option;
use crate::overwrite_option;
use crate::sidecars::socks5_proxy::Socks5ProxyConfig;
use crate::Merge;
use crate::Overwrite;

type Result<T> = std::result::Result<T, BaseConfigError>;

/// Errors related to base configuration parsing.
#[derive(Debug, thiserror::Error)]
pub enum BaseConfigError {
    /// The URL for a cache peer could not be parsed.
    #[error("invalid cache peer url: {0}")]
    InvalidCachePeerUrl(#[from] url::ParseError),
}

/// Data source name variants for the catalog.
#[derive(Clone, Debug, Deserialize)]
pub enum CatalogDSN {
    /// A direct PostgreSQL connection string.
    Postgres(String),
    /// A file path containing the DSN.
    DSNFile(String),
    /// A list of catalog cache peer URLs.
    CatalogCache(Vec<url::Url>),
}

impl From<&str> for CatalogDSN {
    fn from(s: &str) -> Self {
        Self::Postgres(s.to_string())
    }
}

impl TryFrom<Vec<&str>> for CatalogDSN {
    type Error = BaseConfigError;

    fn try_from(ss: Vec<&str>) -> std::result::Result<Self, Self::Error> {
        let urls: Vec<url::Url> = ss
            .into_iter()
            .map(TryFrom::try_from)
            .collect::<std::result::Result<_, _>>()
            .map_err(BaseConfigError::InvalidCachePeerUrl)?;

        Ok(Self::CatalogCache(urls))
    }
}

impl std::fmt::Display for CatalogDSN {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Postgres(s) => write!(f, "{s}"),
            Self::DSNFile(s) => write!(f, "{s}"),
            Self::CatalogCache(urls) => write!(
                f,
                "{}",
                urls.iter()
                    .map(|url| ToString::to_string(url).trim_end_matches('/').to_string())
                    .collect::<Vec<String>>()
                    .join(";")
            ),
        }
    }
}

/// Object store configuration.
#[derive(Clone, Debug, Deserialize)]
pub struct ObjectStore {
    #[serde(rename = "type")]
    pub type_: Option<String>,
    pub bucket_name: Option<String>,
}

impl ObjectStore {
    /// Returns the object store type, panicking if unset.
    pub fn type_(&self) -> &str {
        self.type_.as_ref().expect("must set ObjectStore.type_")
    }

    /// Returns the bucket name, panicking if unset.
    pub fn bucket_name(&self) -> &str {
        self.bucket_name
            .as_ref()
            .expect("must set ObjectStore.bucket_name")
    }
}

impl Merge for ObjectStore {
    fn merge(&mut self, other: Self) {
        merge_option(&mut self.type_, other.type_);
        merge_option(&mut self.bucket_name, other.bucket_name);
    }
}

/// CPU and memory resource requests and limits for a container.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Resources {
    pub cpu_limit: Option<String>,
    pub cpu_request: Option<String>,
    pub memory_limit: Option<String>,
    pub memory_request: Option<String>,
}

impl Merge for Resources {
    fn merge(&mut self, other: Self) {
        self.cpu_limit.overwrite(other.cpu_limit);
        self.cpu_request.overwrite(other.cpu_request);
        self.memory_limit.overwrite(other.memory_limit);
        self.memory_request.overwrite(other.memory_request);
    }
}

/// Replica count and rolling update configuration.
#[derive(Clone, Debug, Deserialize)]
pub struct Scaling {
    pub replicas: Option<u32>,
    pub rolling_update_max_surge: Option<PercentOrCount>,
    pub rolling_update_max_unavailable: Option<u32>,
    pub stateful_set_partition: Option<u32>,
}

impl Default for Scaling {
    fn default() -> Self {
        Self {
            replicas: Some(3),
            rolling_update_max_surge: None,
            rolling_update_max_unavailable: None,
            stateful_set_partition: None,
        }
    }
}

impl Merge for Scaling {
    fn merge(&mut self, other: Self) {
        overwrite_option(&mut self.replicas, other.replicas);
        overwrite_option(
            &mut self.rolling_update_max_unavailable,
            other.rolling_update_max_unavailable,
        );
        overwrite_option(
            &mut self.rolling_update_max_surge,
            other.rolling_update_max_surge,
        );
        overwrite_option(
            &mut self.stateful_set_partition,
            other.stateful_set_partition,
        );
    }
}

impl Scaling {
    /// Returns the configured replica count, defaulting to 3.
    pub fn replicas(&self) -> u32 {
        self.replicas.unwrap_or(3)
    }
}

/// Overrides for application-level metadata and settings.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ApplicationOverrides {
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,
    pub min_ready_seconds: Option<u32>,
    #[serde(default)]
    pub match_label_selectors: BTreeMap<String, String>,
}

impl Merge for ApplicationOverrides {
    fn merge(&mut self, other: Self) {
        self.labels.merge(other.labels);
        self.annotations.merge(other.annotations);
        overwrite_option(&mut self.min_ready_seconds, other.min_ready_seconds);
        self.match_label_selectors
            .merge(other.match_label_selectors);
    }
}

/// Overrides applied to the pod spec of a workload.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct PodSpecOverrides {
    #[serde(default)]
    pub env_vars: BTreeMap<String, String>,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,
    pub termination_grace_period_seconds: Option<u32>,
    pub dns_config: Option<PodDNSConfig>,
    pub share_process_namespace: Option<bool>,
    pub service_account: Option<String>,

    pub security_context: Option<PodSecurityContext>,

    #[serde(default)]
    pub affinities: Vec<Affinity>,
    #[serde(default)]
    pub tolerations: Vec<Toleration>,

    #[serde(default)]
    pub image_pull_secrets: Vec<String>,
}

impl Merge for PodSpecOverrides {
    fn merge(&mut self, other: Self) {
        self.env_vars.merge(other.env_vars);
        self.labels.merge(other.labels);
        self.annotations.merge(other.annotations);
        overwrite_option(
            &mut self.termination_grace_period_seconds,
            other.termination_grace_period_seconds,
        );
        self.dns_config.merge_from(other.dns_config);
        self.share_process_namespace
            .merge_from(other.share_process_namespace);
        overwrite_option(&mut self.service_account, other.service_account);

        overwrite_option(&mut self.security_context, other.security_context);

        if !other.affinities.is_empty() {
            self.affinities = other.affinities;
        }

        if !other.tolerations.is_empty() {
            self.tolerations = other.tolerations;
        }

        if !other.image_pull_secrets.is_empty() {
            self.image_pull_secrets = other.image_pull_secrets;
        }
    }
}

impl PodSpecOverrides {
    fn apply(&self, pod_spec: &mut PodSpec) {
        if let Some(gp) = self.termination_grace_period_seconds {
            pod_spec.set_termination_grace_period_seconds(gp);
        }
        if let Some(dns_config) = &self.dns_config {
            pod_spec.set_dns_config(dns_config.clone());
        }
        if let Some(share_process_namespace) = &self.share_process_namespace {
            pod_spec.set_share_process_namespace(*share_process_namespace);
        }
        if let Some(service_account) = &self.service_account {
            pod_spec.set_service_account(service_account);
        }
        for affinity in &self.affinities {
            pod_spec.push_affinity(affinity.clone());
        }

        for toleration in &self.tolerations {
            pod_spec.push_toleration(toleration.clone());
        }

        for secret in &self.image_pull_secrets {
            pod_spec.push_image_pull_secret(secret);
        }

        if let Some(ctx) = &self.security_context {
            pod_spec.set_security_context(ctx.clone());
        }
    }
}

/// Overrides applied to a specific container within a workload.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ContainerOverrides {
    pub command: Option<Vec<String>>,
    pub image: Option<Reference>,
    #[serde(default)]
    pub env_vars: BTreeMap<String, String>,
    pub resources: Option<Resources>,

    pub http_bind_addr: Option<SocketAddr>,
    pub grpc_bind_addr: Option<SocketAddr>,
    pub gossip_bind_addr: Option<SocketAddr>,

    pub http_readiness_probe: Option<HTTPProbe>,
    pub http_startup_probe: Option<HTTPProbe>,
}

impl Merge for ContainerOverrides {
    fn merge(&mut self, other: Self) {
        self.image.overwrite(other.image);
        self.env_vars.merge(other.env_vars);
        merge_option(&mut self.resources, other.resources);
        if let Some(command) = other.command {
            self.command = Some(command);
        }
        merge_option(&mut self.http_readiness_probe, other.http_readiness_probe);
        merge_option(&mut self.http_startup_probe, other.http_startup_probe);
        overwrite_option(&mut self.http_bind_addr, other.http_bind_addr);
        overwrite_option(&mut self.grpc_bind_addr, other.grpc_bind_addr);
        overwrite_option(&mut self.gossip_bind_addr, other.gossip_bind_addr);
    }
}

impl ContainerOverrides {
    /// Merges additional environment variables into the container overrides.
    pub(crate) fn merge_env(&mut self, env: impl IntoIterator<Item = (&'static str, String)>) {
        let mut to_merge = env.into_iter().map(|(k, v)| (k.to_string(), v)).collect();

        self.env_vars.append(&mut to_merge);
    }

    fn apply(&self, container: &mut Container) {
        for (key, value) in &self.env_vars {
            container.env_var(key, value);
        }

        if let Some(command) = &self.command {
            container.command = Some(command.to_vec());
        }

        if let Some(image) = &self.image {
            container.image = Some(image.to_string());
        }

        if let Some(resources) = &self.resources {
            if let Some(cpu_limit) = &resources.cpu_limit {
                container.set_cpu_limit(cpu_limit.clone());
            }
            if let Some(memory_limit) = &resources.memory_limit {
                container.set_mem_limit(memory_limit.clone());
            }
            if let Some(cpu_request) = &resources.cpu_request {
                container.set_cpu_request(cpu_request.clone());
            }
            if let Some(memory_request) = &resources.memory_request {
                container.set_mem_request(memory_request.clone());
            }
        }

        let mut ports: Vec<ContainerPort> = Vec::new();
        if let Some(addr) = self.http_bind_addr {
            ports.push(ContainerPort {
                container_port: addr.port() as i32,
                name: Some("http".to_string()),
                ..Default::default()
            });

            if let Some(override_probe) = &self.http_readiness_probe {
                let mut probe: HTTPProbe = Default::default();
                probe.path = Some("/health".to_string());
                probe.port = Some(addr.port() as i32);
                probe.merge(override_probe.clone());
                container.set_readiness_probe(probe);
            }

            if let Some(override_probe) = &self.http_startup_probe {
                let mut probe: HTTPProbe = Default::default();
                probe.path = Some("/health".to_string());
                probe.port = Some(addr.port() as i32);
                probe.merge(override_probe.clone());
                container.set_startup_probe(probe);
            }
        }
        if let Some(addr) = self.grpc_bind_addr {
            ports.push(ContainerPort {
                container_port: addr.port() as i32,
                name: Some("grpc".to_string()),
                ..Default::default()
            });
        }
        if let Some(addr) = self.gossip_bind_addr {
            ports.push(ContainerPort {
                container_port: addr.port() as i32,
                name: Some("gossip".to_string()),
                protocol: Some("UDP".to_string()),
                ..Default::default()
            });
        }
        container.append_container_ports(ports);
    }
}

/// Template for creating a PersistentVolumeClaim attached to a StatefulSet.
#[derive(Clone, Debug, Deserialize)]
pub struct PvcTemplate {
    pub mount_container: Option<String>,
    #[serde(default)]
    pub access_modes: Vec<AccessMode>,
    pub storage_request: Option<String>,
    pub storage_class: Option<String>,
    pub mount_path: Option<String>,
}

impl PvcTemplate {
    fn mount_container(&self) -> &str {
        self.mount_container.as_ref().expect("").as_str()
    }

    fn storage_request(&self) -> &str {
        self.storage_request.as_ref().expect("").as_str()
    }

    fn mount_path(&self) -> &str {
        self.mount_path.as_ref().expect("").as_str()
    }
}

impl Merge for PvcTemplate {
    fn merge(&mut self, other: Self) {
        if !other.access_modes.is_empty() {
            self.access_modes = other.access_modes;
        }
        overwrite_option(&mut self.storage_request, other.storage_request);
        overwrite_option(&mut self.mount_path, other.mount_path);
    }
}

/// Overrides applied to a Service resource.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ServiceOverrides {
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,
    #[serde(default)]
    pub match_label_selectors: BTreeMap<String, String>,
    pub publish_not_ready_addresses: Option<bool>,
    pub cluster_ip: Option<String>,
}

impl Merge for ServiceOverrides {
    fn merge(&mut self, other: Self) {
        self.labels.merge(other.labels);
        self.annotations.merge(other.annotations);
        self.match_label_selectors
            .merge(other.match_label_selectors);
        overwrite_option(
            &mut self.publish_not_ready_addresses,
            other.publish_not_ready_addresses,
        );
        overwrite_option(&mut self.cluster_ip, other.cluster_ip);
    }
}

impl ServiceOverrides {
    fn apply(&self, svc: &mut Service) {
        let spec = svc.spec.get_or_insert_with(default);
        spec.cluster_ip = self.cluster_ip.clone();
        spec.publish_not_ready_addresses = self.publish_not_ready_addresses.clone();
        if !self.match_label_selectors.is_empty() {
            spec.selector = Some(self.match_label_selectors.clone());
        }
    }
}

/// Overrides applied to a PodDisruptionBudget resource.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct PodDisruptionBudgetOverrides {
    pub spec: Option<PodDisruptionBudgetSpec>,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub annotations: BTreeMap<String, String>,
}

impl Merge for PodDisruptionBudgetOverrides {
    fn merge(&mut self, other: Self) {
        self.labels.merge(other.labels);
        self.annotations.merge(other.annotations);
        deep_merge_option(&mut self.spec, other.spec);
    }
}

/// Configuration for ingester peer discovery.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct IngesterConfig {
    pub hosts: Vec<String>,
    pub gossip_port: u16,
    pub grpc_port: u16,
    pub http_port: u16,
}

impl IngesterConfig {
    /// Returns gRPC socket addresses for all ingester hosts.
    pub fn grpc_addresses(&self) -> Vec<String> {
        self.hosts
            .iter()
            .map(|s| format!("{s}:{}", self.grpc_port))
            .collect()
    }

    /// Returns gossip protocol socket addresses for all ingester hosts.
    pub fn gossip_addresses(&self) -> Vec<String> {
        self.hosts
            .iter()
            .map(|s| format!("{s}:{}", self.gossip_port))
            .collect()
    }
}

/// A configuration abstraction used to render [`k8s_openapi`] data structures for a given
/// application. For example, a "querier" component needs a Deployment, a
/// Service, a PodDisruptionBudget, etc. This data structure facilitates configuring those resources
/// for the component without needing to explicitly set every single value in the full
/// [`k8s_openapi`] data structure.
///
/// There are two key traits that make this struct work. First, [`Deserialize`], which enables this
/// struct to be loaded at runtime via CLI flags or CRDs. Second, the ['Merge'] trait in combination
/// with the fact that all elements are either [`Option<T>`] or a collection type like [`BTreeMap`];
/// this enables multiple levels of successive overrides to be applied.
///
/// For more detail about override ordering, see the docstrings on [`ComponentManager`](crate::components::ComponentManager).
///
/// The primary responsibility of a [`ComponentConfig`] (after all overrides have been resolved) is
/// to render [`k8s_openapi`] Kubernetes resources for a given component. Examples of this happening
/// can be seen in the [`ComponentConfig::full_deployment`] and [`ComponentConfig::full_stateful_set`]
/// methods, both of which produce a [`klunky::resourceset::ResourceSet`]. This resource set
/// abstraction is the more or less final state of a component's Kubernetes resources before they
/// are either serialized to disk in a local render mode or patched to a live Kubernetes API to
/// actually deploy the component/application.
#[derive(Clone, Debug, Deserialize)]
pub struct ComponentConfig {
    #[serde(default)]
    pub app_name: String,
    pub component: Option<String>,
    pub namespace: Option<String>,
    #[serde(default)]
    pub images: BTreeMap<String, Reference>,
    pub primary_container_name: Option<String>,

    pub catalog_dsn: Option<CatalogDSN>,
    #[serde(default)]
    pub ingester_addresses: Vec<Url>,
    pub ingester_config: Option<IngesterConfig>,

    pub app_overrides: Option<ApplicationOverrides>,
    pub pod_spec_overrides: Option<PodSpecOverrides>,
    #[serde(default)]
    pub container_overrides: BTreeMap<String, ContainerOverrides>,
    pub service_overrides: Option<ServiceOverrides>,
    pub pdb_overrides: Option<PodDisruptionBudgetOverrides>,

    pub socks5_proxy_config: Option<Socks5ProxyConfig>,
    pub jaeger_config: Option<JaegerConfig>,
    pub istio_config: Option<IstioConfig>,
    pub vault_config: Option<VaultConfig>,

    pub scaling: Option<Scaling>,

    pub object_store: Option<ObjectStore>,

    #[serde(default)]
    pub pvc_templates: BTreeMap<String, PvcTemplate>,
}

impl Default for ComponentConfig {
    fn default() -> Self {
        Self {
            container_overrides: Default::default(),

            app_name: String::new(),
            component: Default::default(),
            namespace: Default::default(),

            images: BTreeMap::new(),
            primary_container_name: None,
            catalog_dsn: Default::default(),
            ingester_addresses: Default::default(),
            ingester_config: Default::default(),

            app_overrides: Default::default(),
            pod_spec_overrides: Default::default(),
            service_overrides: Default::default(),
            pdb_overrides: Default::default(),

            socks5_proxy_config: Default::default(),
            jaeger_config: Default::default(),
            istio_config: Default::default(),
            vault_config: Default::default(),

            scaling: Default::default(),

            object_store: Default::default(),

            pvc_templates: Default::default(),
        }
    }
}

impl Merge for ComponentConfig {
    fn merge(&mut self, other: Self) {
        if self.app_name.is_empty() {
            self.app_name = other.app_name;
        }
        overwrite_option(&mut self.namespace, other.namespace);
        overwrite_option(&mut self.component, other.component);
        self.images.merge(other.images);
        overwrite_option(&mut self.primary_container_name, other.primary_container_name);
        overwrite_option(&mut self.catalog_dsn, other.catalog_dsn);
        if !other.ingester_addresses.is_empty() {
            self.ingester_addresses = other.ingester_addresses;
        }
        overwrite_option(&mut self.ingester_config, other.ingester_config);

        merge_option(&mut self.app_overrides, other.app_overrides);
        merge_option(&mut self.pod_spec_overrides, other.pod_spec_overrides);
        self.container_overrides.merge(other.container_overrides);
        merge_option(&mut self.service_overrides, other.service_overrides);
        merge_option(&mut self.pdb_overrides, other.pdb_overrides);

        overwrite_option(&mut self.socks5_proxy_config, other.socks5_proxy_config);
        overwrite_option(&mut self.jaeger_config, other.jaeger_config);
        overwrite_option(&mut self.istio_config, other.istio_config);
        overwrite_option(&mut self.vault_config, other.vault_config);

        merge_option(&mut self.scaling, other.scaling);

        merge_option(&mut self.object_store, other.object_store);

        self.pvc_templates.merge(other.pvc_templates);
    }
}

impl ComponentConfig {
    pub(crate) fn must_get_namespace(&self) -> &str {
        &self
            .namespace
            .as_ref()
            .expect("ComponentConfig.namespace must be set")
            .as_str()
    }

    /// Returns the primary container name, panicking if unset.
    pub fn primary_container_name(&self) -> &str {
        self.primary_container_name
            .as_deref()
            .expect("ComponentConfig.primary_container_name must be set")
    }

    /// Returns the scaling configuration, panicking if unset.
    pub fn must_get_scaling(&self) -> &Scaling {
        self.scaling
            .as_ref()
            .expect("ComponentConfig.scaling must be set")
    }

    /// Sets an environment variable on the named container only if not already set.
    pub fn set_env_var_if_unset(
        &mut self,
        container_name: &str,
        key: &str,
        value: impl Into<String>,
    ) {
        let container_overrides = &mut self.container_overrides;

        if !container_overrides.contains_key(container_name) {
            container_overrides.insert(container_name.to_owned(), Default::default());
        }

        let env_vars = &mut container_overrides
            .get_mut(container_name)
            .unwrap()
            .env_vars;

        if !env_vars.contains_key(key) {
            env_vars.insert(key.to_string(), value.into());
        }
    }

    pub(crate) fn new_pod_disruption_budget(&self) -> Option<PodDisruptionBudget> {
        self.pdb_overrides.as_ref().map(|i| {
            let mut pdb = PodDisruptionBudget {
                metadata: ObjectMeta {
                    name: Some(self.app_name.clone()),
                    namespace: Some(self.must_get_namespace().to_string()),
                    ..Default::default()
                },
                spec: i.spec.clone(),
                ..Default::default()
            };
            if i.labels.len() > 0 {
                pdb.metadata.labels = Some(i.labels.clone());
            }
            if i.annotations.len() > 0 {
                pdb.metadata.annotations = Some(i.annotations.clone());
            }
            pdb
        })
    }

    pub(crate) fn new_service(&self) -> Service {
        let mut ports = Vec::new();

        for container_override in self.container_overrides.values() {
            if let Some(addr) = container_override.gossip_bind_addr {
                ports.push(ServicePort {
                    name: Some("gossip".to_string()),
                    protocol: Some("UDP".to_string()),
                    port: addr.port() as i32,
                    ..Default::default()
                });
            };
            if let Some(addr) = container_override.grpc_bind_addr {
                ports.push(ServicePort {
                    name: Some("grpc".to_string()),
                    port: addr.port() as i32,
                    ..Default::default()
                });
            };
            if let Some(addr) = container_override.http_bind_addr {
                ports.push(ServicePort {
                    name: Some("http".to_string()),
                    app_protocol: Some("http2".to_string()),
                    port: addr.port() as i32,
                    ..Default::default()
                });
            };
        }

        let mut svc = base::service(
            &self.app_name,
            self.must_get_namespace(),
            ports,
            Default::default(),
        );

        if let Some(service_overrides) = &self.service_overrides {
            service_overrides.apply(&mut svc);
        }

        if let Some(annotations) = self
            .service_overrides
            .as_ref()
            .map(|i| i.annotations.clone())
        {
            svc.append_annotations(&mut annotations.iter().collect::<Vec<_>>().iter());
        }

        if let Some(labels) = self.service_overrides.as_ref().map(|i| i.labels.clone()) {
            svc.append_labels(&mut labels.iter().collect::<Vec<_>>().iter());
        }

        svc
    }

    pub(crate) fn new_deployment(&self) -> Deployment {
        let mut dep = base::deployment(&self.app_name, self.must_get_namespace());
        self.apply(&mut dep);

        if let Some(s) = self
            .app_overrides
            .as_ref()
            .map(|i| i.min_ready_seconds.clone())
            .flatten()
        {
            dep.set_min_ready_seconds(s);
        }

        if let Some(s) = self
            .app_overrides
            .as_ref()
            .map(|i| i.match_label_selectors.clone())
        {
            for (key, value) in s {
                dep.insert_selector_match_label(key, value);
            }
        }

        let scaling = self.must_get_scaling();
        dep.set_replicas(scaling.replicas());
        if scaling.rolling_update_max_surge.is_some()
            || scaling.rolling_update_max_unavailable.is_some()
        {
            dep.set_rolling_update(
                scaling.rolling_update_max_surge.clone(),
                scaling.rolling_update_max_unavailable,
            );
        }

        dep
    }

    pub(crate) fn new_stateful_set(&self) -> StatefulSet {
        let mut ss = base::stateful_set(&self.app_name, self.must_get_namespace());
        self.apply(&mut ss);

        if let Some(s) = self
            .app_overrides
            .as_ref()
            .map(|i| i.min_ready_seconds.clone())
            .flatten()
        {
            ss.set_min_ready_seconds(s);
        }

        if let Some(s) = self
            .app_overrides
            .as_ref()
            .map(|i| i.match_label_selectors.clone())
        {
            for (key, value) in s {
                ss.insert_selector_match_label(key, value);
            }
        }

        ss.set_replicas(self.must_get_scaling().replicas())
            .set_service_name(self.app_name.as_str());

        let scaling = self.must_get_scaling();
        if scaling.rolling_update_max_surge.is_some() || scaling.stateful_set_partition.is_some() {
            ss.set_rolling_update(
                scaling.rolling_update_max_surge.clone(),
                scaling.stateful_set_partition,
            );
        }

        for (name, template) in &self.pvc_templates {
            let mut pvc = base::persistent_volume_claim(name.as_str());
            pvc.set_storage_request(template.storage_request());
            for access_mode in &template.access_modes {
                pvc.push_access_mode(access_mode.clone());
            }
            if let Some(class) = &template.storage_class {
                pvc.set_storage_class(class.clone());
            }
            ss.push_pvc_template(pvc);

            ss.get_container_by_name(template.mount_container())
                .expect("the volume mount container must exist")
                .push_volume_mount(VolumeMount {
                    mount_path: template.mount_path().to_string(),
                    name: name.clone(),
                });
        }

        ss
    }

    /// Builds a complete [`ResourceSet`] with a Deployment, Service, and optional PodDisruptionBudget.
    pub fn full_deployment(&self) -> ResourceSet {
        let mut resources: ResourceSet = Default::default();

        let d = self.new_deployment();
        resources.deployments.insert(self.app_name.clone(), d);

        let svc = self.new_service();
        resources.services.insert(self.app_name.clone(), svc);

        if let Some(pdb) = self.new_pod_disruption_budget() {
            resources
                .pod_distruption_budgets
                .insert(self.app_name.clone(), pdb);
        }

        resources
    }

    /// Builds a complete [`ResourceSet`] with a StatefulSet, Service, and optional PodDisruptionBudget.
    pub fn full_stateful_set(&self) -> ResourceSet {
        let mut resources: ResourceSet = Default::default();

        let ss = self.new_stateful_set();
        resources.stateful_sets.insert(self.app_name.clone(), ss);

        let svc = self.new_service();
        resources.services.insert(self.app_name.clone(), svc);

        if let Some(pdb) = self.new_pod_disruption_budget() {
            resources
                .pod_distruption_budgets
                .insert(self.app_name.clone(), pdb);
        }

        resources
    }

    fn apply<T: HasContainers + EnvVarsMixin + HasMetadata + HasPodTemplateSpec>(
        &self,
        app: &mut T,
    ) {
        self.apply_configs(app);
        self.apply_overrides(app);

        // anything that depends on the existence of a primary container must be configured after
        // applying overrides, which is where container configuration gets reified into actual
        // containers on the K8s app
        if let Some(cfg) = &self.jaeger_config {
            cfg.apply(app);
        }
    }

    fn apply_configs<T: HasContainers + EnvVarsMixin + HasMetadata + HasPodTemplateSpec>(
        &self,
        app: &mut T,
    ) {
        if let Some(cfg) = &self.socks5_proxy_config {
            cfg.apply(app);
        }

        if let Some(cfg) = &self.istio_config {
            cfg.apply(app);
        }

        if let Some(cfg) = &self.vault_config {
            cfg.apply(app);
        }
    }

    fn apply_overrides<T: HasContainers + EnvVarsMixin + HasMetadata + HasPodTemplateSpec>(
        &self,
        app: &mut T,
    ) {
        let Self {
            app_overrides,
            pod_spec_overrides,
            container_overrides,
            ..
        } = self;
        if let Some(app_overrides) = app_overrides {
            app.append_labels(app_overrides.labels.iter().collect::<Vec<_>>().iter())
                .append_annotations(app_overrides.annotations.iter().collect::<Vec<_>>().iter());
        }
        if let Some(pod_spec_overrides) = pod_spec_overrides {
            let pod_template_spec = app.get_pod_template_spec_mut();
            pod_template_spec
                .append_annotations(
                    pod_spec_overrides
                        .annotations
                        .iter()
                        .collect::<Vec<_>>()
                        .iter(),
                )
                .append_labels(pod_spec_overrides.labels.iter().collect::<Vec<_>>().iter());
            let pod_spec = app.get_pod_spec_mut();
            pod_spec_overrides.apply(pod_spec);
        }

        for (name, overrides) in container_overrides {
            let image = self
                .images
                .get(name)
                .map(|r| r.whole())
                .unwrap_or_default();
            let mut container = base::container(name, image);
            overrides.apply(&mut container);
            app.push_container(container);
        }
    }

    /// Generates gRPC peer URLs for the component's StatefulSet pods.
    pub fn get_grpc_peers(&self, container_name: &str) -> Vec<url::Url> {
        let service_name = self.app_name.as_str();
        let port = self
            .container_overrides
            .get(container_name)
            .expect("must have overrides for container '{container_name}' to get grpc peers for it")
            .grpc_bind_addr
            .expect("have a grpc bind address")
            .port();
        (0..)
            .take(self.must_get_scaling().replicas() as usize)
            .map(|i| {
                url::Url::parse(format!("http://{service_name}-{i}.{service_name}:{port}").as_str())
            })
            .collect::<std::result::Result<Vec<_>, _>>()
            .expect("always produces a valid shared grpc url")
    }

    /// Returns a comma-separated string of gRPC peer addresses.
    pub fn get_grpc_addresses(&self, container_name: &str) -> String {
        self.get_grpc_peers(container_name)
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }
}

pub(crate) fn persistent_volume_claim(name: impl Into<String>) -> PersistentVolumeClaim {
    base::persistent_volume_claim(name)
}
