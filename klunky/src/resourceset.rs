use std::collections::HashMap;
use std::path::PathBuf;

use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::api::apps::v1::StatefulSet;
use k8s_openapi::api::core::v1::Namespace;
use k8s_openapi::api::core::v1::Service;
use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::api::policy::v1::PodDisruptionBudget;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use k8s_openapi::Metadata;
use k8s_openapi::Resource;
use k8s_openapi::{group, kind, version};
use kube::api::PatchParams;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::Issuer;
use regex::Regex;
use serde::Serialize;

use crate::client;
use crate::mixins::containers::HasContainers;
use crate::mixins::envvars::EnvVarsMixin;

type Result<T> = std::result::Result<T, ResourceSetError>;

/// Errors that can occur when operating on a [`ResourceSet`].
#[derive(Debug, thiserror::Error)]
pub enum ResourceSetError {
    /// The specified path is not a directory.
    #[error("not a directory: {0}")]
    NotADirectory(String),

    /// Failed to create a resource via the Kubernetes API.
    #[error("creating resource: {0}")]
    CreatingResource(Box<dyn std::error::Error>),

    /// A namespace was required but not specified.
    #[error("must specify namespace")]
    MissingNamespace,

    /// Failed to write a resource file to disk.
    #[error("writing to file: {0}")]
    WritingToFile(std::io::Error),

    /// Failed to serialize a resource to YAML.
    #[error("serializing to yaml: {0}")]
    SerializingToYaml(serde_yaml::Error),
}

/// A set of related resources meant to be deployed together as a unit.
#[derive(Debug, Default, Serialize)]
pub struct ResourceSet {
    pub deployments: HashMap<String, Deployment>,
    pub stateful_sets: HashMap<String, StatefulSet>,
    pub services: HashMap<String, Service>,
    pub ingresses: HashMap<String, Ingress>,
    pub cert_issuers: HashMap<String, Issuer>,
    pub pod_distruption_budgets: HashMap<String, PodDisruptionBudget>,
}

/// Identifies a specific resource within a [`ResourceSet`] by type and name.
#[derive(Debug)]
pub enum ResourceIndex {
    Deployment(&'static str),
    StatefulSet(&'static str),
    Service(&'static str),
    PodDisruptionBudget(&'static str),
}

/// A typed index for looking up a specific resource type in a [`ResourceSet`].
#[derive(Debug)]
pub struct ResourceIdx<T> {
    name: &'static str,
    _inner: std::marker::PhantomData<T>,
}

/// Creates a new [`ResourceIdx<T>`] with the given name.
pub fn resource_idx<T>(name: &'static str) -> ResourceIdx<T> {
    ResourceIdx {
        name,
        _inner: std::marker::PhantomData,
    }
}

impl ResourceIdx<Deployment> {
    /// Looks up the resource by name in the given [`ResourceSet`].
    pub fn get_rsrc<'a>(&self, set: &'a ResourceSet) -> Option<&'a Deployment> {
        set.deployments.get(self.name)
    }
}

impl ResourceIdx<Service> {
    /// Looks up the resource by name in the given [`ResourceSet`].
    pub fn get_rsrc<'a>(&self, set: &'a ResourceSet) -> Option<&'a Service> {
        set.services.get(self.name)
    }
}

impl ResourceIdx<StatefulSet> {
    /// Looks up the resource by name in the given [`ResourceSet`].
    pub fn get_rsrc<'a>(&self, set: &'a ResourceSet) -> Option<&'a StatefulSet> {
        set.stateful_sets.get(self.name)
    }
}

impl ResourceIdx<PodDisruptionBudget> {
    /// Looks up the resource by name in the given [`ResourceSet`].
    pub fn get_rsrc<'a>(&self, set: &'a ResourceSet) -> Option<&'a PodDisruptionBudget> {
        set.pod_distruption_budgets.get(self.name)
    }
}

impl ResourceSet {
    async fn create(&self, params: &PatchParams, ns: Namespace) -> Result<()> {
        let namespace = ns
            .metadata
            .name
            .clone()
            .ok_or(ResourceSetError::MissingNamespace)?;
        let namespaces = vec![ns];

        //client::create(&self.crds).await.unwrap();
        client::create(params, namespaces.iter())
            .await
            .map_err(ResourceSetError::CreatingResource)?;
        client::create_namespaced(params, self.deployments.values(), namespace.as_str())
            .await
            .map_err(ResourceSetError::CreatingResource)?;
        client::create_namespaced(params, self.stateful_sets.values(), namespace.as_str())
            .await
            .map_err(ResourceSetError::CreatingResource)?;
        client::create_namespaced(params, self.services.values(), namespace.as_str())
            .await
            .map_err(ResourceSetError::CreatingResource)?;
        client::create_namespaced(params, self.ingresses.values(), namespace.as_str())
            .await
            .map_err(ResourceSetError::CreatingResource)?;
        client::create_namespaced(
            params,
            self.pod_distruption_budgets.values(),
            namespace.as_str(),
        )
        .await
        .map_err(ResourceSetError::CreatingResource)?;
        client::create_issuers(params, self.cert_issuers.values(), namespace.as_str())
            .await
            .map_err(ResourceSetError::CreatingResource)?;

        Ok(())
    }

    /// Merges another `ResourceSet` into this one, combining all resource maps.
    pub fn merge(self, other: Self) -> Self {
        let Self {
            mut deployments,
            mut stateful_sets,
            mut services,
            mut ingresses,
            mut cert_issuers,
            mut pod_distruption_budgets,
        } = self;
        let Self {
            deployments: r_deployments,
            stateful_sets: r_stateful_sets,
            services: r_services,
            ingresses: r_ingresses,
            cert_issuers: r_cert_issuers,
            pod_distruption_budgets: r_pod_distruption_budgets,
        } = other;

        deployments.extend(r_deployments);
        stateful_sets.extend(r_stateful_sets);
        services.extend(r_services);
        ingresses.extend(r_ingresses);
        cert_issuers.extend(r_cert_issuers);
        pod_distruption_budgets.extend(r_pod_distruption_budgets);

        Self {
            deployments,
            stateful_sets,
            services,
            ingresses,
            cert_issuers,
            pod_distruption_budgets,
        }
    }

    /// Serializes all resources to YAML files in the given directory.
    pub fn write_to_directory(&mut self, dir: PathBuf) -> Result<()> {
        if !dir.is_dir() {
            return Err(ResourceSetError::NotADirectory(
                dir.to_string_lossy().to_string(),
            ));
        }

        self.sort_env_vars();
        self.sort_containers_by_name();

        write_resources_to_directory(&dir, self.deployments.values())?;
        write_resources_to_directory(&dir, self.stateful_sets.values())?;
        write_resources_to_directory(&dir, self.services.values())?;
        write_resources_to_directory(&dir, self.ingresses.values())?;
        write_resources_to_directory(&dir, self.pod_distruption_budgets.values())?;

        Ok(())
    }

    /// Renders a single resource identified by the given index to a YAML string.
    pub fn render_resource_to_string(&self, index: &ResourceIndex) -> Option<RenderedResource> {
        match index {
            ResourceIndex::Deployment(name) => self.deployments.get(*name).map(get_serialized),
            ResourceIndex::StatefulSet(name) => self.stateful_sets.get(*name).map(get_serialized),
            ResourceIndex::Service(name) => self.services.get(*name).map(get_serialized),
            ResourceIndex::PodDisruptionBudget(name) => {
                self.pod_distruption_budgets.get(*name).map(get_serialized)
            }
        }
    }
}

fn write_resources_to_directory<'a, T>(
    dir: &PathBuf,
    resources: impl Iterator<Item = &'a T>,
) -> Result<()>
where
    T: Serialize + std::fmt::Debug + Resource + Metadata<Ty = ObjectMeta> + 'a,
{
    for resource in resources {
        let RenderedResource { basename, yaml } = get_serialized(resource);
        let path = dir.join(basename);
        std::fs::write(path, yaml.as_bytes()).map_err(ResourceSetError::WritingToFile)?;
    }

    Ok(())
}

/// A resource that has been serialized to YAML, with its file basename.
#[derive(Debug)]
pub struct RenderedResource {
    /// The filename for this resource.
    pub basename: String,
    /// The YAML content.
    pub yaml: String,
}

fn get_serialized<T>(resource: &T) -> RenderedResource
where
    T: Serialize + std::fmt::Debug + Resource + Metadata<Ty = ObjectMeta>,
{
    let filename = if group(resource).is_empty() {
        format!(
            "{version}.{kind}-{namespace}.{metadata_name}.yml",
            version = version(resource),
            kind = kind(resource),
            namespace = resource
                .metadata()
                .namespace
                .clone()
                .expect("resource must have a namespace"),
            metadata_name = resource
                .metadata()
                .name
                .clone()
                .expect("resources must have a name"),
        )
    } else {
        format!(
            "{group}-{version}.{kind}-{namespace}.{metadata_name}.yml",
            group = group(resource),
            version = version(resource),
            kind = kind(resource),
            namespace = resource
                .metadata()
                .namespace
                .clone()
                .expect("resource must have a namespace"),
            metadata_name = resource
                .metadata()
                .name
                .clone()
                .expect("resources must have a name"),
        )
    };
    let mut yaml = serde_yaml::to_string(&resource).unwrap();
    yaml.insert_str(0, "---\n");
    let re = Regex::new("\'").expect("must be able to construct regex");
    RenderedResource {
        basename: filename,
        yaml: re.replace_all(&yaml, "\"").to_string(),
    }
}
