use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use itertools::Itertools;
use linkme::distributed_slice;
use serde::Deserialize;

use klunky::resourceset::ResourceSet;

use super::config::ComponentConfig;
use crate::Merge;

type Result<T> = std::result::Result<T, ComponentError>;

/// Errors that can occur during component operations.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// The specified component is not registered for the current environment.
    #[error("unsupported component: {0}")]
    UnsupportedComponent(String),
}

/// The deployment environment for component configuration.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub enum Environment {
    /// Production environment.
    #[default]
    Production,
    /// Staging environment.
    Staging,
}

/// A compile-time registration entry for a component.
#[derive(Clone, Debug)]
pub struct ComponentRegistration {
    /// The key used in configuration files to reference this component.
    ///
    /// For example, in a config for Production we might have a file that looks like
    /// the following:
    ///
    /// common:
    ///   # overrides the defaults for all components
    /// components:
    ///   querier: # <- config_key
    ///      # ComponentConfig setttings for the single Production querier
    ///   ingester: # <- config_key
    ///      # ComponentConfig setttings for the single Production ingester
    ///   garbage-collector: # <- config_key
    ///      # ComponentConfig setttings for the single Production garbage-collector
    pub config_key: &'static str,

    /// The environment this registration applies to.
    ///
    /// Each environment (Production, Staging) should be expected to have different default
    /// configuration values. This means we need to register components separately for each
    /// environment.
    pub environment: Environment,

    /// Factory function that creates a `Component` from a base config.
    ///
    /// Enable components to specify their own constructor function so that this file doesn't have
    /// to explicitly reference any concrete Component types.
    pub constructor: fn(base: ComponentConfig) -> Box<dyn Component>,
}

/// The static set of component registrations, populated at link time by the `linkme` crate.
#[distributed_slice]
pub static COMPONENT_REGISTRATIONS: [ComponentRegistration];

/// Runtime entry point for the component registration and configuration system.
#[derive(Debug)]
pub struct ComponentManager {
    environment: Environment,
    component_map: BTreeMap<String, ComponentRegistration>,
}

impl ComponentManager {
    /// Creates a new manager for the given environment, filtering registrations to match.
    pub fn new(environment: Environment) -> Self {
        let component_map = COMPONENT_REGISTRATIONS
            .iter()
            .filter_map(|component| {
                if component.environment != environment {
                    return None;
                }
                Some((component.config_key.to_string(), component.clone()))
            })
            .collect();
        Self {
            environment,
            component_map,
        }
    }

    /// This method is where the magic of component configuration overrides happens. There are
    /// several levels of override that happen here, in the following order (lowest to highest
    /// precedence):
    ///
    /// * `base_cfg`: The first argument to this method.
    /// * `Component.environment_config(config_key, environment)`: The environment-specific defaults
    ///   for a given component instance. The "config_key" parameter to this method is given for
    ///   cases where a given component definition is used for multiple concrete components (ie the
    ///   three queriers in Staging).
    /// * `common_overrides`: The second argument to this method.
    /// * `component_overrides`: The third argument to this method.
    ///
    /// Arguments:
    ///
    /// * `base_cfg`: The lowest-precedence config, shared across all components. At the caller
    ///   level, this should be environment-specific but for the sake of this function we don't care
    ///   if it's shared across environments or not.
    ///
    /// * `common_overrides`: The next-lowest precedence config, shared across all components.
    ///   Expected to come from some kind of user input (like CLI flags or CRDs).
    ///
    /// * `component_overrides`: Per-component config overrides. These have the highest override
    ///   priority for each component, overriding the base_cfg, the common_overrides, and each
    ///   component's per-environment default values.
    pub fn get_components_with_overrides(
        &self,
        base_cfg: &ComponentConfig,
        common_overrides: Option<ComponentConfig>,
        component_overrides: BTreeMap<String, ComponentConfig>,
    ) -> Result<BTreeMap<String, Box<dyn Component>>> {
        // all components provided in the given set of overrides must be valid for the environment
        for k in component_overrides.keys() {
            if !self.component_map.contains_key(k) {
                return Err(ComponentError::UnsupportedComponent(k.clone()));
            }
        }

        let components: BTreeMap<String, Rc<RefCell<Box<dyn Component>>>> = self
            .component_map
            .iter()
            .map(|(config_key, registrant)| {
                // initialize the component from the given base config. this configuration is the
                // lowest precedence ComponentConfig for the environment
                let mut component = (registrant.constructor)(base_cfg.clone());

                let component_default_config =
                    component.environment_config(config_key.as_str(), &self.environment);

                let cfg = component.config_mut();

                // the next lowest precedence is the component-provided default ComponentConfig
                cfg.merge(component_default_config);

                // common overrides (which should be provided by either CLI config file or
                // production CRD) provide the next level of overrides, regardless of which
                // component is under consideration
                if let Some(common) = common_overrides.clone() {
                    cfg.merge(common);
                }

                // finally, merge in the component-specific overrides (similar to the common
                // overrides, these should be provided by CLI config file or production CRD)
                if let Some(component_override) =
                    component_overrides.get(config_key.as_str()).cloned()
                {
                    cfg.merge(component_override);
                }

                (config_key.clone(), component)
            })
            // we need an Rc<RefCell<_>> here to facilitate the combinatorial mutations that happen
            // between components below
            .map(|(key, value)| (key, Rc::new(RefCell::new(value))))
            .collect();

        // Each component needs an opportunity to mutate each other components' ComponentConfig after
        // all overrides have been applied. This gives, for example, the ingester the opportunity
        // once its scaling configuration is fully overridden to set a correct ingester addresses
        // on all other components.
        //
        // This collection of transformations is the reason we to wrap each component in an
        // Rc<RefCell<T>> -- to allow multiple mutable references to each component.
        components
            .clone()
            .into_iter()
            .map(|(_, v)| v)
            .combinations(2)
            .for_each(|mut v| {
                let left = v
                    .pop()
                    .expect("there must be at least two elements in this vec");
                let right = v
                    .pop()
                    .expect("there must be at least two elements in this vec");
                left.borrow().mutate_other(right.borrow_mut().config_mut());
                right.borrow().mutate_other(left.borrow_mut().config_mut());
            });

        // Immediately after this loop we safely extract the inner values from the Rc<RefCell<T>>
        // since we don't need that capability outside this scope. It's safe to do this here
        // because there shoul no longer be multiple mutable references to any of the components
        // after this function.
        let components = components
            .into_iter()
            .map(|(k, v)| {
                let mut component = Rc::into_inner(v)
                    .expect("there must only be one reference at this point")
                    .into_inner();
                component.finalize();
                (k, component)
            })
            .collect();

        Ok(components)
    }
}

/// Defines the interface that all components must implement for the configuration override system.
pub trait Component: std::fmt::Debug {
    /// Returns a mutable reference to the component's internal [`ComponentConfig`].
    fn config_mut(&mut self) -> &mut ComponentConfig;

    /// Return a component-specific default ComponentConfig. This method takes a `&self` parameter
    /// for the sake of obeying Rust's object safety rules.
    ///
    /// The `config_key` parameter should match that of the [`ComponentRegistration::config_key`]
    /// field corresponding to the object being referenced -- this is necessary to support a case
    /// where there may be multiple configurable instances of the same concrete [`Component`]
    /// instance. A good example of this can be found in environments where we need to support
    /// multiple queriers -- "shared-querier", "flux-querier", and "internal-querier".
    ///
    /// The `env` key enables implementations to provide environment-specific a base config.
    fn environment_config(&self, config_key: &str, env: &Environment) -> ComponentConfig;

    /// All impls must produce a [`klunky::resourceset::ResourceSet`].
    ///
    /// Components may also take the opportunity to finalize their respective ComponentConfig after
    /// all overrides have been merged in, for example to generate a `Vec<Url>` based on the
    /// configured number of replicas or to produce calculated values of config variables based on
    /// other factors like the amount of memory configured.
    fn resource_set(&self) -> ResourceSet;

    /// Some components need a chance to update internal state based on changes made during config
    /// override merges before generating a [`ResourceSet`]. Changes that happen here specifically
    /// rely on the fact that no more overrides will occur before the [`Component::resource_set`]
    /// method (seen above) is called.
    fn finalize(&mut self) {
        // do nothing by default since not all components will have any internal state concerns
        // after merging in all overrides
    }

    /// Enable each component to modify other components' ComponentConfig by implementing an
    /// optional mutator function. This enables one component to update settings on others, such as
    /// the Ingester providing ingester addresses or the Catalog providing a DSN.
    fn mutate_other(&self, _other_cfg: &mut ComponentConfig) {
        // do nothing by default since most components likely won't mutate others
    }
}
