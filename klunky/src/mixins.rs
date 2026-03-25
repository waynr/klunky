use k8s_openapi::apimachinery::pkg::util::intstr::IntOrString;
use serde::Deserialize;

pub mod cert_issuer;
pub mod containers;
pub mod deployment;
pub mod envvars;
pub mod ingress;
pub mod metadata;
pub mod persistent_volume;
pub mod pod_spec;
pub mod secrets;
pub mod stateful_set;

/// Represents a value that can be either a percentage or an absolute count.
#[derive(Clone, Debug, Deserialize)]
pub enum PercentOrCount {
    /// A percentage value.
    Percent(u32),
    /// An absolute count.
    Count(u32),
}

impl From<PercentOrCount> for IntOrString {
    fn from(poc: PercentOrCount) -> Self {
        match poc {
            PercentOrCount::Percent(v) => IntOrString::String(format!("{v}%")),
            PercentOrCount::Count(v) => IntOrString::Int(v as i32),
        }
    }
}

/// Convenience re-exports of all mixin traits.
pub mod prelude {
    #[allow(unused_imports)]
    use super::cert_issuer::*;
    #[allow(unused_imports)]
    use super::containers::*;
    #[allow(unused_imports)]
    use super::deployment::*;
    #[allow(unused_imports)]
    use super::envvars::*;
    #[allow(unused_imports)]
    use super::ingress::*;
    #[allow(unused_imports)]
    use super::metadata::*;
    #[allow(unused_imports)]
    use super::persistent_volume::*;
    #[allow(unused_imports)]
    use super::pod_spec::*;
    #[allow(unused_imports)]
    use super::secrets::*;
    #[allow(unused_imports)]
    use super::stateful_set::*;
}
