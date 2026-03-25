use k8s_openapi::api::networking::v1::HTTPIngressPath;
use k8s_openapi::api::networking::v1::HTTPIngressRuleValue;
use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::api::networking::v1::IngressBackend;
use k8s_openapi::api::networking::v1::IngressRule;
use k8s_openapi::api::networking::v1::IngressServiceBackend;
use k8s_openapi::api::networking::v1::IngressTLS;
use k8s_openapi::api::networking::v1::ServiceBackendPort;

/// Methods for adding HTTP routing rules to an [`Ingress`].
pub trait IngressRuleMixin {
    /// Adds an HTTP prefix-based routing rule that forwards traffic to the given service and port.
    fn http_service_prefix_rule(
        self,
        host: Option<String>,
        service_name: impl Into<String>,
        path: impl Into<String>,
        port: i32,
    ) -> Self;
}

impl IngressRuleMixin for Ingress {
    fn http_service_prefix_rule(
        mut self,
        host: Option<String>,
        service_name: impl Into<String>,
        path: impl Into<String>,
        port: i32,
    ) -> Self {
        let host = host.map(Into::into);
        let rule = IngressRule {
            host,
            http: Some(HTTPIngressRuleValue {
                paths: vec![HTTPIngressPath {
                    path: Some(path.into()),
                    path_type: "Prefix".into(),
                    backend: IngressBackend {
                        service: Some(IngressServiceBackend {
                            port: Some(ServiceBackendPort {
                                number: Some(port),
                                ..Default::default()
                            }),
                            name: service_name.into(),
                        }),
                        ..Default::default()
                    },
                }],
            }),
            ..Default::default()
        };

        self.spec.as_mut().map(|spec| {
            spec.rules.as_mut().map(|rules| {
                rules.push(rule);
            })
        });

        self
    }
}

/// Methods for adding TLS configuration to an [`Ingress`].
pub trait IngressTlsMixin {
    /// Adds a TLS entry with the given hosts and secret name.
    fn tls(self, hosts: Vec<String>, secret_name: impl Into<String>) -> Self;
}

impl IngressTlsMixin for Ingress {
    fn tls(mut self, hosts: Vec<String>, secret_name: impl Into<String>) -> Self {
        let tls = IngressTLS {
            hosts: Some(hosts),
            secret_name: Some(secret_name.into()),
        };

        if let Some(ref mut spec) = &mut self.spec {
            if let Some(tlss) = &mut spec.tls {
                tlss.push(tls);
            } else {
                spec.tls = Some(vec![tls]);
            }
        }
        self
    }
}
