use kube_custom_resources_rs::cert_manager_io::v1::issuers::Issuer;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::IssuerAcme;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::IssuerAcmePrivateKeySecretRef;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::IssuerAcmeSolvers;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::IssuerAcmeSolversHttp01;
use kube_custom_resources_rs::cert_manager_io::v1::issuers::IssuerAcmeSolversHttp01Ingress;

/// Methods for configuring ACME certificate issuance on a cert-manager [`Issuer`].
pub trait AcmeMixin {
    /// Configures the issuer with ACME settings including server URL, email, private key secret, and HTTP01 ingress solver.
    fn acme(
        self,
        server: impl Into<String>,
        email: impl Into<String>,
        private_key_secret_ref: impl Into<String>,
        ingress_class_name: impl Into<String>,
    ) -> Self;
}

impl AcmeMixin for Issuer {
    fn acme(
        mut self,
        server: impl Into<String>,
        email: impl Into<String>,
        private_key_secret_ref: impl Into<String>,
        ingress_class_name: impl Into<String>,
    ) -> Self {
        let acme = Some(IssuerAcme {
            email: Some(email.into()),
            server: server.into(),
            private_key_secret_ref: IssuerAcmePrivateKeySecretRef {
                key: None,
                name: private_key_secret_ref.into(),
            },
            solvers: Some(vec![IssuerAcmeSolvers {
                http01: Some(IssuerAcmeSolversHttp01 {
                    ingress: Some(IssuerAcmeSolversHttp01Ingress {
                        ingress_class_name: Some(ingress_class_name.into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }]),
            ..Default::default()
        });
        self.spec.acme = acme;

        self
    }
}
