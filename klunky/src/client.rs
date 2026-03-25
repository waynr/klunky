use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use k8s_openapi::ClusterResourceScope;
use k8s_openapi::Metadata;
use k8s_openapi::NamespaceResourceScope;
use k8s_openapi::Resource;
use kube::api::Api;
use kube::api::PatchParams;
use kube::core::params::Patch;
use kube::Client;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::Issuer;
use serde::de::DeserializeOwned;
use serde::Serialize;

/// Applies cluster-scoped resources to the Kubernetes API using server-side apply.
pub async fn create<'a, T>(
    params: &PatchParams,
    resources: impl Iterator<Item = &'a T>,
) -> std::result::Result<(), Box<dyn std::error::Error>>
where
    T: Serialize
        + Clone
        + std::fmt::Debug
        + DeserializeOwned
        + Resource<Scope = ClusterResourceScope>
        + Metadata<Ty = ObjectMeta>
        + 'a,
{
    let client = Client::try_default().await.unwrap();
    let api: Api<T> = Api::all(client);

    do_create(params, api, resources).await?;

    Ok(())
}

/// Applies namespace-scoped resources to the Kubernetes API using server-side apply.
pub async fn create_namespaced<'a, T>(
    params: &PatchParams,
    resources: impl Iterator<Item = &'a T>,
    namespace: &str,
) -> std::result::Result<(), Box<dyn std::error::Error>>
where
    T: Serialize
        + Clone
        + std::fmt::Debug
        + DeserializeOwned
        + Resource<Scope = NamespaceResourceScope>
        + Metadata<Ty = ObjectMeta>
        + 'a,
{
    let client = Client::try_default().await.unwrap();
    let api: Api<T> = Api::namespaced(client, namespace);

    do_create(params, api, resources).await?;

    Ok(())
}

async fn do_create<'a, T>(
    params: &PatchParams,
    api: Api<T>,
    resources: impl Iterator<Item = &'a T>,
) -> std::result::Result<(), Box<dyn std::error::Error>>
where
    T: Serialize
        + Clone
        + std::fmt::Debug
        + DeserializeOwned
        + Resource
        + Metadata<Ty = ObjectMeta>
        + 'a,
{
    for resource in resources {
        let name = resource
            .metadata()
            .name
            .as_ref()
            .map(|s| s.as_str())
            .unwrap();
        let patch = Patch::Apply(resource.clone());
        let patched = api.patch(name, params, &patch).await?;
        let kind = T::KIND;
        let namespace = patched
            .metadata()
            .namespace
            .as_ref()
            .map(|s| s.as_str())
            .unwrap_or("");
        println!("patched {kind} named {name} in {namespace}");
    }

    Ok(())
}

use kube::Resource as _;

/// Applies cert-manager [`Issuer`] resources to the Kubernetes API using server-side apply.
pub async fn create_issuers<'a>(
    params: &PatchParams,
    issuers: impl Iterator<Item = &'a Issuer>,
    namespace: &str,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let client = Client::try_default().await.unwrap();
    let api: Api<Issuer> = Api::namespaced(client, namespace);

    for issuer in issuers {
        let name = &issuer.metadata.name.clone().unwrap();

        let patch = Patch::Apply(issuer.clone());
        let patched = api.patch(name, params, &patch).await?;
        let kind = Issuer::kind(&());
        let namespace = patched
            .meta()
            .namespace
            .as_ref()
            .map(|s| s.as_str())
            .unwrap_or("");
        println!("patched {kind} named {name} in {namespace}");
    }

    Ok(())
}
