use k8s_openapi::{
    api::core::v1::{
        Affinity, NodeAffinity, NodeSelector, NodeSelectorRequirement, NodeSelectorTerm,
        PodAffinityTerm, PodAntiAffinity, WeightedPodAffinityTerm,
    },
    apimachinery::pkg::apis::meta::v1::{LabelSelector, LabelSelectorRequirement},
};

/// Creates an [`Affinity`] with a required pod anti-affinity rule that prevents co-scheduling pods with the same `app.kubernetes.io/instance` label on the same node.
pub fn pod_anti_affinity_required(name: impl Into<String>) -> Affinity {
    Affinity {
        pod_anti_affinity: Some(PodAntiAffinity {
            required_during_scheduling_ignored_during_execution: Some(vec![PodAffinityTerm {
                topology_key: "kubernetes.io/hostname".to_string(),
                label_selector: Some(LabelSelector {
                    match_expressions: Some(vec![LabelSelectorRequirement {
                        key: "app.kubernetes.io/instance".to_string(),
                        operator: "In".to_string(),
                        values: Some(vec![name.into()]),
                    }]),
                    ..Default::default()
                }),
                ..Default::default()
            }]),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Creates an [`Affinity`] with a preferred (weight 100) pod anti-affinity rule that discourages co-scheduling pods with the same `app.kubernetes.io/instance` label on the same node.
pub fn pod_anti_affinity_preferred(name: impl Into<String>) -> Affinity {
    Affinity {
        pod_anti_affinity: Some(PodAntiAffinity {
            preferred_during_scheduling_ignored_during_execution: Some(vec![
                WeightedPodAffinityTerm {
                    weight: 100,
                    pod_affinity_term: PodAffinityTerm {
                        topology_key: "kubernetes.io/hostname".to_string(),
                        label_selector: Some(LabelSelector {
                            match_expressions: Some(vec![LabelSelectorRequirement {
                                key: "app.kubernetes.io/instance".to_string(),
                                operator: "In".to_string(),
                                values: Some(vec![name.into()]),
                            }]),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                },
            ]),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Creates an [`Affinity`] with a required node affinity rule matching nodes where the given label key equals the given value.
pub fn node_affinity(
    selector_key: impl Into<String>,
    selector_value: impl Into<String>,
) -> Affinity {
    Affinity {
        node_affinity: Some(NodeAffinity {
            required_during_scheduling_ignored_during_execution: Some(NodeSelector {
                node_selector_terms: vec![NodeSelectorTerm {
                    match_expressions: Some(vec![NodeSelectorRequirement {
                        key: selector_key.into(),
                        operator: "In".to_string(),
                        values: Some(vec![selector_value.into()]),
                    }]),
                    ..Default::default()
                }],
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}
