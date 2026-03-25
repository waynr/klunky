# klunky

A Rust workspace with crates designed for building and managing Kubernetes
resources programmatically. Provides type-safe builders, mixins, and a
compile time dynamically-discoverable component system that allows the same
core operator to be used in different deployment contexts.

## Workspace Structure

This workspace contains 3 crates:

- **`klunky`** — Base K8s resource builders, mixin traits, and resource set management
- **`komponents`** — Component configuration, registration, and override system
- **`klunky-operator`** — CLI skeleton for rendering and deploying resources

## Build and Test

See [the contributing doc](CONTRIBUTING.md) for details about building and
testing.

## Architecture

### `klunky` 

Provides factory functions and mixin traits for constructing Kubernetes
resources in a type-safe manner. The primary collection type used to deploy
resources to a namespace is the `ResourceSet`, which is designed to be merged
with other `ResourceSet`s in support of deployment scenarios with different
ancillary service needs (ie network mesh sidecars, swappable components, etc).

## `komponents`

Layers a configuration and override system on top of `klunky`. Components are
registered at compile time via `linkme`, enabling plug-and-play registration
registration of mixins at compile time.

## `klunky-operator`

Provides the CLI entry point, wiring together the rendering and deployment of
resources defined through the component system.
