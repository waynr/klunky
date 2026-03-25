use k8s_openapi::api::core::v1::Container;
use k8s_openapi::api::core::v1::EnvVar;
use k8s_openapi::api::core::v1::EnvVarSource;
use k8s_openapi::api::core::v1::ObjectFieldSelector;
use k8s_openapi::api::core::v1::SecretKeySelector;

use crate::default;

use super::containers::HasContainers;

/// Methods for managing environment variables on containers and resources.
pub trait EnvVarsMixin {
    /// Sets a plain environment variable with the given name and value.
    fn env_var(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self;

    /// Sets an environment variable sourced from a Kubernetes secret.
    fn env_var_from_secret(
        &mut self,
        var_name: impl Into<String>,
        secret_key: impl Into<String>,
        secret_name: impl Into<String>,
        optional: bool,
    ) -> &mut Self;

    /// Sets an environment variable sourced from a pod field reference.
    fn env_var_from_field_ref(
        &mut self,
        var_name: impl Into<String>,
        field_path: impl Into<String>,
    ) -> &mut Self;

    /// Sorts environment variables alphabetically by name.
    fn sort_env_vars(&mut self);
}

impl EnvVarsMixin for Container {
    fn env_var(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        let var = EnvVar {
            name: name.into(),
            value: Some(value.into()),
            value_from: None,
        };
        self.env = if let Some(mut env) = self.env.take() {
            env.push(var);
            Some(env)
        } else {
            Some(vec![var])
        };

        self
    }

    fn env_var_from_secret(
        &mut self,
        var_name: impl Into<String>,
        secret_key: impl Into<String>,
        secret_name: impl Into<String>,
        optional: bool,
    ) -> &mut Self {
        let selector = SecretKeySelector {
            key: secret_key.into(),
            name: secret_name.into(),
            optional: Some(optional),
        };
        let src = EnvVarSource {
            config_map_key_ref: None,
            field_ref: None,
            resource_field_ref: None,
            secret_key_ref: Some(selector),
        };
        let var = EnvVar {
            name: var_name.into(),
            value: None,
            value_from: Some(src),
        };
        self.env = if let Some(mut env) = self.env.take() {
            env.push(var);
            Some(env)
        } else {
            Some(vec![var])
        };

        self
    }

    fn env_var_from_field_ref(
        &mut self,
        var_name: impl Into<String>,
        field_path: impl Into<String>,
    ) -> &mut Self {
        self.env.get_or_insert_with(default).push(EnvVar {
            name: var_name.into(),
            value_from: Some(EnvVarSource {
                field_ref: Some(ObjectFieldSelector {
                    api_version: Some("v1".into()),
                    field_path: field_path.into(),
                }),
                ..Default::default()
            }),
            ..Default::default()
        });

        self
    }

    fn sort_env_vars(&mut self) {
        if let Some(env_vars) = self.env.as_mut() {
            env_vars.sort_by(|left, right| left.name.cmp(&right.name));
        }
    }
}

impl<T> EnvVarsMixin for T
where
    T: HasContainers,
{
    fn env_var(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        let name = name.into();
        let value = value.into();
        for container in self.containers_mut() {
            container.env_var(name.clone(), value.clone());
        }
        self
    }

    fn env_var_from_secret(
        &mut self,
        var_name: impl Into<String>,
        secret_key: impl Into<String>,
        secret_name: impl Into<String>,
        optional: bool,
    ) -> &mut Self {
        let var_name = var_name.into();
        let secret_name = secret_name.into();
        let secret_key = secret_key.into();
        for container in self.containers_mut() {
            container.env_var_from_secret(
                var_name.clone(),
                secret_key.clone(),
                secret_name.clone(),
                optional,
            );
        }

        self
    }

    fn env_var_from_field_ref(
        &mut self,
        var_name: impl Into<String>,
        field_path: impl Into<String>,
    ) -> &mut Self {
        let var_name = var_name.into();
        let field_path = field_path.into();
        for container in self.containers_mut() {
            container.env_var_from_field_ref(var_name.clone(), field_path.clone());
        }

        self
    }

    fn sort_env_vars(&mut self) {
        for container in self.containers_mut() {
            container.sort_env_vars();
        }
    }
}
