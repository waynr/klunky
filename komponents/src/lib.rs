use std::collections::BTreeMap;

use klunky::{mixins::containers::HTTPProbe, reexports::k8s_openapi::DeepMerge};
use oci_spec::distribution::Reference;

pub mod addons;
pub mod components;
pub mod config;
pub mod sidecars;

pub trait Overwrite {
    fn overwrite(&mut self, other: Self);
}

impl<T> Overwrite for T {
    fn overwrite(&mut self, other: Self) {
        *self = other;
    }
}

pub trait Merge {
    fn merge(&mut self, other: Self);

    fn left_merge(self, mut other: Self) -> Self
    where
        Self: Sized,
    {
        other.merge(self);
        other
    }

    fn merge_option(&mut self, other: Option<Self>)
    where
        Self: Sized,
    {
        if let Some(other) = other {
            self.merge(other);
        }
    }
}

impl Merge for String {
    fn merge(&mut self, other: Self) {
        *self = other;
    }
}

impl Merge for Reference {
    fn merge(&mut self, other: Self) {
        *self = other;
    }
}

impl<K: Ord, V: Merge> Merge for BTreeMap<K, V> {
    fn merge(&mut self, other: Self) {
        for (k, v) in other.into_iter() {
            if let Some(current) = self.get_mut(&k) {
                current.merge(v);
            } else {
                self.insert(k, v);
            }
        }
    }
}

pub fn deep_merge_option<T: DeepMerge>(left: &mut Option<T>, right: Option<T>) {
    if let Some(right) = right {
        if let Some(left) = left {
            left.merge_from(right);
        } else {
            *left = Some(right);
        }
    }
}

pub fn merge_option<T: Merge>(left: &mut Option<T>, right: Option<T>) {
    if let Some(right) = right {
        if let Some(left) = left {
            left.merge(right);
        } else {
            *left = Some(right);
        }
    }
}

pub fn overwrite_option<T>(left: &mut Option<T>, right: Option<T>) {
    if right.is_some() {
        *left = right;
    }
}

impl Merge for HTTPProbe {
    fn merge(&mut self, other: Self) {
        overwrite_option(&mut self.path, other.path);
        overwrite_option(&mut self.port, other.port);
        overwrite_option(&mut self.failure_threshold, other.failure_threshold);
        overwrite_option(&mut self.initial_delay_seconds, other.initial_delay_seconds);
        overwrite_option(&mut self.period_seconds, other.period_seconds);
        overwrite_option(&mut self.success_threshold, other.success_threshold);
        overwrite_option(
            &mut self.termination_grace_period_seconds,
            other.termination_grace_period_seconds,
        );
        overwrite_option(&mut self.timeout_seconds, other.timeout_seconds);
    }
}
