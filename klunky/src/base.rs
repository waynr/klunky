use std::collections::BTreeMap;

use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::api::apps::v1::StatefulSet;
use k8s_openapi::api::core::v1::Container;
use k8s_openapi::api::core::v1::Namespace;
use k8s_openapi::api::core::v1::ResourceRequirements;
use k8s_openapi::api::core::v1::Service;
use k8s_openapi::api::core::v1::ServicePort;
use k8s_openapi::api::core::v1::ServiceSpec;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use k8s_openapi::apimachinery::pkg::util::intstr::IntOrString;

use crate::default;

/// Creates a [`Container`] with the given name and image, pre-initialized with empty resource limits, volume mounts, ports, and env vars.
pub fn container(name: impl Into<String>, image: impl Into<String>) -> Container {
    Container {
        name: name.into(),
        image: Some(image.into()),
        resources: Some(ResourceRequirements {
            limits: Some(BTreeMap::new()),
            requests: Some(BTreeMap::new()),
            ..default()
        }),
        volume_mounts: Some(Vec::new()),
        ports: Some(Vec::new()),
        env: Some(Vec::new()),
        ..Default::default()
    }
}

/// Creates a [`Deployment`] with the given name and namespace.
pub fn deployment(name: impl Into<String>, namespace: impl Into<String>) -> Deployment {
    let name = name.into();
    Deployment {
        metadata: ObjectMeta {
            name: Some(name.clone()),
            namespace: Some(namespace.into()),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Creates a [`StatefulSet`] with the given name and namespace.
pub fn stateful_set(name: impl Into<String>, namespace: impl Into<String>) -> StatefulSet {
    let name = name.into();
    StatefulSet {
        metadata: ObjectMeta {
            name: Some(name.clone()),
            namespace: Some(namespace.into()),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Creates a [`Namespace`] with the given name.
pub fn namespace(name: impl Into<String>) -> Namespace {
    Namespace {
        metadata: ObjectMeta {
            name: Some(name.into()),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Creates a [`Service`] with the given name, namespace, ports, and selector.
pub fn service(
    name: impl Into<String>,
    namespace: impl Into<String>,
    ports: Vec<ServicePort>,
    selector: BTreeMap<String, String>,
) -> Service {
    Service {
        metadata: ObjectMeta {
            name: Some(name.into()),
            namespace: Some(namespace.into()),
            ..Default::default()
        },
        spec: Some(ServiceSpec {
            ports: Some(ports),
            selector: Some(selector),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Creates a [`ServicePort`] with the given port, optional target port, protocol, and app protocol.
pub fn service_port(
    port: i32,
    target_port: Option<i32>,
    ip_protocol: Option<String>,
    app_protocol: Option<String>,
) -> ServicePort {
    ServicePort {
        port,
        target_port: target_port.map(IntOrString::Int),
        protocol: ip_protocol,
        app_protocol,
        ..Default::default()
    }
}

use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::api::networking::v1::IngressSpec;

/// Creates an [`Ingress`] with the given name and ingress class, pre-initialized with empty rules.
pub fn ingress(name: impl Into<String>, class: impl Into<String>) -> Ingress {
    let name = name.into();
    Ingress {
        metadata: ObjectMeta {
            name: Some(name.clone()),
            ..Default::default()
        },
        spec: Some(IngressSpec {
            ingress_class_name: Some(class.into()),
            rules: Some(Vec::new()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

use kube_custom_resources_rs::cert_manager_io::v1::issuers::Issuer;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::IssuerSpec;

/// Creates a cert-manager [`Issuer`] with the given name.
pub fn cert_issuer(name: impl Into<String>) -> Issuer {
    let name = name.into();
    Issuer {
        metadata: ObjectMeta {
            name: Some(name),
            ..Default::default()
        },
        spec: IssuerSpec {
            ..Default::default()
        },
        ..Default::default()
    }
}

use k8s_openapi::api::core::v1::PersistentVolumeClaim;

/// Creates a [`PersistentVolumeClaim`] with the given name.
pub fn persistent_volume_claim(name: impl Into<String>) -> PersistentVolumeClaim {
    PersistentVolumeClaim {
        metadata: ObjectMeta {
            name: Some(name.into()),
            ..Default::default()
        },
        spec: Some(default()),
        ..Default::default()
    }
}
