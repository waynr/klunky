//! Type-safe builders and mixin traits for constructing Kubernetes resources.

pub mod affinities;
pub mod base;
pub mod client;
pub mod mixins;
pub mod resourceset;

/// Re-exports of core dependencies for downstream crates.
pub mod reexports {
    pub use k8s_openapi;
    pub use kube;
}

/// Implements `Deref`, `DerefMut`, `AsRef`, and `AsMut` for types that contain a `ResourceSet` field named `resources`.
#[macro_export]
macro_rules! impl_asref_deref {
    ($t:ty) => {
        impl Deref for $t {
            type Target = ResourceSet;

            fn deref(&self) -> &Self::Target {
                &self.resources
            }
        }

        impl DerefMut for $t {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.resources
            }
        }

        impl<T> AsRef<T> for $t
        where
            T: ?Sized,
            <$t as Deref>::Target: AsRef<T>,
        {
            fn as_ref(&self) -> &T {
                self.deref().as_ref()
            }
        }

        impl<T> AsMut<T> for $t
        where
            <$t as Deref>::Target: AsMut<T>,
        {
            fn as_mut(&mut self) -> &mut T {
                self.deref_mut().as_mut()
            }
        }
    };
}

/// Shorthand for `Default::default()`.
pub fn default<T: Default>() -> T {
    Default::default()
}
