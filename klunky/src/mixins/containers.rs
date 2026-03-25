use k8s_openapi::api::core::v1::Container;

use super::pod_spec::HasPodSpec;
use crate::default;

/// Provide mutable access to a given resource's inner [`Container`]s. This should be implemented
/// for any type that implements [`HasPodSpec`].
pub trait HasContainers {
    /// Adds a container to the resource's pod spec.
    fn push_container(&mut self, container: Container) -> &mut Self;

    /// Adds an init container to the resource's pod spec.
    fn push_init_container(&mut self, container: Container) -> &mut Self;

    /// Appends multiple containers to the resource's pod spec.
    fn append_containers(&mut self, container: impl IntoIterator<Item = Container>) -> &mut Self;

    /// Returns mutable references to all containers in the resource's pod spec.
    fn containers_mut(&mut self) -> impl IntoIterator<Item = &mut Container>;

    /// Returns a mutable reference to the container with the given name, if it exists.
    fn get_container_by_name(&mut self, name: impl Into<String>) -> Option<&mut Container>;

    /// Sorts containers and their ports alphabetically by name.
    fn sort_containers_by_name(&mut self);
}

impl<T> HasContainers for T
where
    T: HasPodSpec,
{
    fn push_container(&mut self, container: Container) -> &mut Self {
        self.get_pod_spec_mut().containers.push(container);
        self
    }

    fn push_init_container(&mut self, container: Container) -> &mut Self {
        self.get_pod_spec_mut()
            .init_containers
            .get_or_insert_with(default)
            .push(container);
        self
    }

    fn append_containers(&mut self, containers: impl IntoIterator<Item = Container>) -> &mut Self {
        self.get_pod_spec_mut()
            .containers
            .append(&mut containers.into_iter().collect());
        self
    }

    fn containers_mut(&mut self) -> impl IntoIterator<Item = &mut Container> {
        self.get_pod_spec_mut().containers.iter_mut()
    }

    fn get_container_by_name(&mut self, name: impl Into<String>) -> Option<&mut Container> {
        let name = name.into();
        self.get_pod_spec_mut()
            .containers
            .iter_mut()
            .find(|c| c.name == name)
    }

    fn sort_containers_by_name(&mut self) {
        self.get_pod_spec_mut()
            .containers
            .sort_by(|left, right| left.name.cmp(&right.name));

        for container in self.containers_mut() {
            if let Some(ports) = &mut container.ports {
                ports.sort_by(|left, right| left.name.cmp(&right.name));
            }
        }
    }
}

use super::super::resourceset::ResourceSet;

impl HasContainers for ResourceSet {
    fn push_container(&mut self, _container: Container) -> &mut Self {
        tracing::warn!("cannot push a single container to a ResourceSet");
        self
    }

    fn push_init_container(&mut self, container: Container) -> &mut Self {
        for (_name, deployment) in &mut self.deployments {
            deployment
                .get_pod_spec_mut()
                .init_containers
                .get_or_insert_with(default)
                .push(container.clone());
        }
        for (_name, stateful_set) in &mut self.stateful_sets {
            stateful_set
                .get_pod_spec_mut()
                .init_containers
                .get_or_insert_with(default)
                .push(container.clone());
        }
        self
    }

    fn append_containers(&mut self, _containers: impl IntoIterator<Item = Container>) -> &mut Self {
        tracing::warn!("cannot append containers to a ResourceSet");
        self
    }

    fn containers_mut(&mut self) -> impl IntoIterator<Item = &mut Container> {
        let deployments = self
            .deployments
            .values_mut()
            .map(|ds| ds.containers_mut())
            .flatten();
        let stateful_sets = self
            .stateful_sets
            .values_mut()
            .map(|ds| ds.containers_mut())
            .flatten();
        deployments.chain(stateful_sets)
    }

    fn get_container_by_name(&mut self, _name: impl Into<String>) -> Option<&mut Container> {
        tracing::warn!("cannot get container by name from a ResourceSet");
        None
    }

    fn sort_containers_by_name(&mut self) {
        for (_k, v) in &mut self.deployments {
            v.sort_containers_by_name();
        }
        for (_k, v) in &mut self.stateful_sets {
            v.sort_containers_by_name();
        }
    }
}

pub mod container_ext {
    use k8s_openapi::api::core::v1::Capabilities;
    use k8s_openapi::api::core::v1::Container;
    use k8s_openapi::api::core::v1::ContainerPort as ApiContainerPort;
    use k8s_openapi::api::core::v1::VolumeMount as ApiVolumeMount;
    use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
    use k8s_openapi::DeepMerge;
    use serde::Deserialize;

    use crate::default;

    /// Kubernetes container image pull policy.
    #[derive(Debug)]
    pub enum ImagePullPolicy {
        Always,
        Never,
        IfNotPresent,
    }

    impl From<ImagePullPolicy> for String {
        fn from(ipp: ImagePullPolicy) -> Self {
            match ipp {
                ImagePullPolicy::Always => String::from("Always"),
                ImagePullPolicy::Never => String::from("Never"),
                ImagePullPolicy::IfNotPresent => String::from("IfNotPresent"),
            }
        }
    }

    /// Kubernetes container restart policy.
    #[derive(Debug)]
    pub enum RestartPolicy {
        Always,
    }

    impl From<RestartPolicy> for String {
        fn from(rp: RestartPolicy) -> Self {
            match rp {
                RestartPolicy::Always => String::from("Always"),
            }
        }
    }

    /// Configuration for a container port mapping.
    #[derive(Debug, Default)]
    pub struct ContainerPort {
        pub container_port: i32,
        pub host_ip: Option<String>,
        pub host_port: Option<i32>,
        pub name: Option<String>,
        pub protocol: Option<String>,
    }

    impl From<ContainerPort> for ApiContainerPort {
        fn from(cp: ContainerPort) -> Self {
            Self {
                container_port: cp.container_port,
                host_ip: cp.host_ip,
                host_port: cp.host_port,
                name: cp.name,
                protocol: cp.protocol,
            }
        }
    }

    /// Configuration for mounting a volume into a container.
    #[derive(Clone, Debug)]
    pub struct VolumeMount {
        pub mount_path: String,
        pub name: String,
    }

    impl From<VolumeMount> for ApiVolumeMount {
        fn from(vm: VolumeMount) -> Self {
            Self {
                mount_path: vm.mount_path,
                name: vm.name,
                ..Default::default()
            }
        }
    }

    use k8s_openapi::api::core::v1::HTTPGetAction;
    use k8s_openapi::api::core::v1::Probe as ApiProbe;
    use k8s_openapi::apimachinery::pkg::util::intstr::IntOrString;

    /// Configuration for an HTTP-based health probe.
    #[derive(Clone, Debug, Deserialize)]
    pub struct HTTPProbe {
        pub path: Option<String>,
        pub port: Option<i32>,

        pub failure_threshold: Option<i32>,
        pub initial_delay_seconds: Option<i32>,
        pub period_seconds: Option<i32>,
        pub success_threshold: Option<i32>,
        pub termination_grace_period_seconds: Option<i64>,
        pub timeout_seconds: Option<i32>,
    }

    impl Default for HTTPProbe {
        fn default() -> Self {
            Self {
                path: None,
                port: None,
                failure_threshold: Some(3),
                initial_delay_seconds: None,
                period_seconds: Some(1),
                success_threshold: None,
                termination_grace_period_seconds: None,
                timeout_seconds: Some(1),
            }
        }
    }

    impl From<(&str, i32)> for HTTPProbe {
        fn from((path, port): (&str, i32)) -> Self {
            Self {
                path: Some(path.into()),
                port: Some(port),
                ..default()
            }
        }
    }

    impl From<HTTPProbe> for ApiProbe {
        fn from(p: HTTPProbe) -> Self {
            let HTTPProbe {
                path,
                port,
                failure_threshold,
                initial_delay_seconds,
                period_seconds,
                success_threshold,
                termination_grace_period_seconds,
                timeout_seconds,
            } = p;
            let http = HTTPGetAction {
                path,
                port: IntOrString::Int(port.expect("must set HTTProbe.port")),
                scheme: Some("HTTP".to_string()),
                ..default()
            };
            Self {
                failure_threshold,
                http_get: Some(http),
                initial_delay_seconds,
                period_seconds,
                success_threshold,
                termination_grace_period_seconds,
                timeout_seconds,
                ..default()
            }
        }
    }

    impl From<&HTTPGetAction> for HTTPProbe {
        fn from(action: &HTTPGetAction) -> Self {
            let HTTPGetAction { path, port, .. } = action.clone();
            Self {
                path: path,
                port: Some(match port {
                    IntOrString::String(s) => s
                        .parse()
                        .expect("must be able to parse HTTPGetAction port into i32"),
                    IntOrString::Int(i) => i,
                }),
                //action.port.try_into().expect("must always convert to i32"),
                ..default()
            }
        }
    }

    /// Extension methods for configuring a [`Container`].
    pub trait ContainerExt {
        /// Sets the container's command.
        fn set_command(&mut self, ss: impl IntoIterator<Item = impl Into<String>>) -> &mut Self;

        /// Sets the container's arguments.
        fn set_args(&mut self, ss: impl IntoIterator<Item = impl Into<String>>) -> &mut Self;

        /// Sets the container's restart policy.
        fn set_restart_policy(&mut self, s: RestartPolicy) -> &mut Self;

        /// Sets the container's image pull policy.
        fn set_image_pull_policy(&mut self, s: ImagePullPolicy) -> &mut Self;

        /// Sets the container's CPU request.
        fn set_cpu_request(&mut self, r: String) -> &mut Self;

        /// Sets the container's CPU limit.
        fn set_cpu_limit(&mut self, r: String) -> &mut Self;

        /// Sets the container's memory request.
        fn set_mem_request(&mut self, r: String) -> &mut Self;

        /// Sets the container's memory limit.
        fn set_mem_limit(&mut self, r: String) -> &mut Self;

        /// Sets the container's readiness probe.
        fn set_readiness_probe(&mut self, r: impl Into<ApiProbe>) -> &mut Self;

        /// Sets the container's startup probe.
        fn set_startup_probe(&mut self, r: impl Into<ApiProbe>) -> &mut Self;

        /// Merges the given capabilities into the container's security context.
        fn push_security_context_capabilities(&mut self, s: Capabilities) -> &mut Self;

        /// Appends container port mappings.
        fn append_container_ports(
            &mut self,
            s: impl IntoIterator<Item = impl Into<ContainerPort>>,
        ) -> &mut Self;

        /// Appends volume mounts to the container.
        fn append_volume_mounts(
            &mut self,
            s: impl IntoIterator<Item = impl Into<VolumeMount>>,
        ) -> &mut Self;

        /// Adds a single volume mount to the container.
        fn push_volume_mount(&mut self, v: VolumeMount) -> &mut Self;
    }

    impl ContainerExt for Container {
        fn set_command(&mut self, ss: impl IntoIterator<Item = impl Into<String>>) -> &mut Self {
            self.command = Some(ss.into_iter().map(Into::into).collect());
            self
        }

        fn set_args(&mut self, ss: impl IntoIterator<Item = impl Into<String>>) -> &mut Self {
            self.args = Some(ss.into_iter().map(Into::into).collect());
            self
        }

        fn set_restart_policy(&mut self, rp: RestartPolicy) -> &mut Self {
            self.restart_policy = Some(rp.into());
            self
        }

        fn set_image_pull_policy(&mut self, ipp: ImagePullPolicy) -> &mut Self {
            self.image_pull_policy = Some(ipp.into());
            self
        }

        fn set_cpu_request(&mut self, r: String) -> &mut Self {
            self.resources
                .get_or_insert_with(default)
                .requests
                .get_or_insert_with(default)
                .insert("cpu".into(), Quantity(r));
            self
        }

        fn set_cpu_limit(&mut self, r: String) -> &mut Self {
            self.resources
                .get_or_insert_with(default)
                .limits
                .get_or_insert_with(default)
                .insert("cpu".into(), Quantity(r));
            self
        }

        fn set_mem_request(&mut self, r: String) -> &mut Self {
            self.resources
                .get_or_insert_with(default)
                .requests
                .get_or_insert_with(default)
                .insert("memory".into(), Quantity(r));
            self
        }

        fn set_mem_limit(&mut self, r: String) -> &mut Self {
            self.resources
                .get_or_insert_with(default)
                .limits
                .get_or_insert_with(default)
                .insert("memory".into(), Quantity(r));
            self
        }

        fn set_readiness_probe(&mut self, r: impl Into<ApiProbe>) -> &mut Self {
            *self.readiness_probe.get_or_insert_with(default) = r.into();
            self
        }

        fn set_startup_probe(&mut self, r: impl Into<ApiProbe>) -> &mut Self {
            *self.startup_probe.get_or_insert_with(default) = r.into();
            self
        }

        fn push_security_context_capabilities(&mut self, s: Capabilities) -> &mut Self {
            self.security_context
                .get_or_insert_with(default)
                .capabilities
                .get_or_insert_with(default)
                .merge_from(s);
            self
        }

        fn append_container_ports(
            &mut self,
            ps: impl IntoIterator<Item = impl Into<ContainerPort>>,
        ) -> &mut Self {
            self.ports.get_or_insert_with(default).append(
                &mut ps
                    .into_iter()
                    .map(Into::into)
                    .map(ApiContainerPort::from)
                    .collect(),
            );
            self
        }

        fn append_volume_mounts(
            &mut self,
            vms: impl IntoIterator<Item = impl Into<VolumeMount>>,
        ) -> &mut Self {
            self.volume_mounts.get_or_insert_with(default).append(
                &mut vms
                    .into_iter()
                    .map(Into::into)
                    .map(ApiVolumeMount::from)
                    .collect(),
            );
            self
        }

        fn push_volume_mount(&mut self, v: VolumeMount) -> &mut Self {
            self.volume_mounts
                .get_or_insert_with(default)
                .push(v.into());
            self
        }
    }
}

pub use container_ext::*;
