use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::api::apps::v1::StatefulSet;
use k8s_openapi::api::batch::v1::Job;
use k8s_openapi::api::core::v1::Pod;
use k8s_openapi::api::core::v1::PodTemplateSpec;
use k8s_openapi::api::core::v1::Service;
use k8s_openapi::api::policy::v1::PodDisruptionBudget;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;

use crate::default;

/// Provides mutable access to a resource's [`ObjectMeta`].
pub trait HasObjectMeta {
    /// Returns a mutable reference to the resource's [`ObjectMeta`].
    fn get_object_meta_mut(&mut self) -> &mut ObjectMeta;
}

macro_rules! impl_has_object_meta {
    ($t:ty) => {
        impl HasObjectMeta for $t {
            fn get_object_meta_mut(&mut self) -> &mut ObjectMeta {
                &mut self.metadata
            }
        }
    };
}

impl_has_object_meta!(Deployment);
impl_has_object_meta!(StatefulSet);
impl_has_object_meta!(Job);
impl_has_object_meta!(Pod);
impl_has_object_meta!(Service);
impl_has_object_meta!(PodDisruptionBudget);

impl HasObjectMeta for PodTemplateSpec {
    fn get_object_meta_mut(&mut self) -> &mut ObjectMeta {
        self.metadata.get_or_insert_with(default)
    }
}

/// Methods for adding annotations and labels to a resource's metadata.
pub trait HasMetadata {
    /// Adds an annotation to the resource's metadata.
    fn push_annotation(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self;

    /// Adds multiple annotations to the resource's metadata.
    fn append_annotations<'a, S: Into<String> + Clone + 'a>(
        &mut self,
        kvs: impl IntoIterator<Item = &'a (S, S)>,
    ) -> &mut Self;

    /// Adds a label to the resource's metadata.
    fn push_label(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self;

    /// Adds multiple labels to the resource's metadata.
    fn append_labels<'a, S: Into<String> + Clone + 'a>(
        &mut self,
        kvs: impl IntoIterator<Item = &'a (S, S)>,
    ) -> &mut Self;
}

impl<T: HasObjectMeta> HasMetadata for T {
    fn push_annotation(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.get_object_meta_mut()
            .annotations
            .get_or_insert_with(default)
            .insert(key.into(), value.into());

        self
    }

    fn append_annotations<'a, S: Into<String> + Clone + 'a>(
        &mut self,
        kvs: impl IntoIterator<Item = &'a (S, S)>,
    ) -> &mut Self {
        for (key, value) in kvs {
            self.push_annotation(
                Into::<String>::into(key.clone()),
                Into::<String>::into(value.clone()),
            );
        }
        self
    }

    fn push_label(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.get_object_meta_mut()
            .labels
            .get_or_insert_with(default)
            .insert(key.into(), value.into());

        self
    }

    fn append_labels<'a, S: Into<String> + Clone + 'a>(
        &mut self,
        kvs: impl IntoIterator<Item = &'a (S, S)>,
    ) -> &mut Self {
        for (key, value) in kvs {
            self.push_label(
                Into::<String>::into(key.clone()),
                Into::<String>::into(value.clone()),
            );
        }
        self
    }
}
