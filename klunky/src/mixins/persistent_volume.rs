use k8s_openapi::api::core::v1::PersistentVolumeClaim;
use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
use serde::Deserialize;

use crate::default;

/// Persistent volume access modes.
#[derive(Clone, Debug, Deserialize)]
pub enum AccessMode {
    /// The volume can be mounted as read-write by a single node.
    ReadWriteOnce,
}

impl std::fmt::Display for AccessMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            AccessMode::ReadWriteOnce => String::from("ReadWriteOnce"),
        };
        write!(f, "{}", s)
    }
}

/// Extension methods for configuring a [`PersistentVolumeClaim`].
pub trait PersistentVolumeClaimExt {
    /// Adds an access mode to the claim.
    fn push_access_mode(&mut self, v: AccessMode) -> &mut Self;

    /// Sets the storage size request.
    fn set_storage_request(&mut self, v: impl Into<String>) -> &mut Self;

    /// Sets the storage class name.
    fn set_storage_class(&mut self, v: impl Into<String>) -> &mut Self;
}

impl PersistentVolumeClaimExt for PersistentVolumeClaim {
    fn push_access_mode(&mut self, v: AccessMode) -> &mut Self {
        self.spec
            .get_or_insert_with(default)
            .access_modes
            .get_or_insert_with(default)
            .push(v.to_string());
        self
    }

    fn set_storage_request(&mut self, v: impl Into<String>) -> &mut Self {
        self.spec
            .get_or_insert_with(default)
            .resources
            .get_or_insert_with(default)
            .requests
            .get_or_insert_with(default)
            .insert("storage".to_string(), Quantity(v.into()));
        self
    }

    fn set_storage_class(&mut self, v: impl Into<String>) -> &mut Self {
        self.spec.get_or_insert_with(default).storage_class_name = Some(v.into());
        self
    }
}
